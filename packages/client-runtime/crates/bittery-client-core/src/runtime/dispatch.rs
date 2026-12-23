//! Sending accepted Operations, and surviving everything the network does to them.
//!
//! Only an authoritative semantic outcome ends an accepted Operation. A transport answer moves
//! two things and nothing else: a diagnostic attempt count and the next time this Device may try
//! again. There is deliberately no attempt limit, no discard, and no path that treats an HTTP
//! status as a semantic result — reading an answer is `outcome.rs`'s job, and completing on one
//! is a single reconciliation plan.

#[cfg(test)]
#[path = "dispatch_failure_scope_tests.rs"]
mod failure_scope_tests;

#[cfg(test)]
#[path = "vault_retirement_dispatch_tests.rs"]
mod vault_retirement_dispatch_tests;

use super::outcome::{CompletionResult, OutcomeResolutionAuthBudget, SemanticAnswer};
use super::*;
use crate::{
    auth_http::AuthenticatedOutcome,
    platform_storage::CurrentSessionDocument,
    replica::{OperationKind, OperationSchedulingState, ReplicaSnapshot},
    AccountId,
};
use async_trait::async_trait;
use std::collections::HashMap;

/// How long one local send may hold an Operation before another pass may try it again.
///
/// The value only trades wasted duplicate sends against how long a stalled attempt can delay a
/// retry. It is not a correctness bound, so it does not have to be right.
pub(crate) const DISPATCH_LEASE_MS: u64 = 30_000;

/// The first retry waits a second, and no retry ever waits more than five minutes.
const BASE_BACKOFF_MS: u64 = 1_000;
const MAX_BACKOFF_MS: u64 = 5 * 60 * 1_000;

/// Doubles per attempt up to the ceiling, and never overflows however long an Account is offline.
///
/// The delay is deliberately not randomized. One Device retrying its own accepted work is not a
/// thundering herd, and a reproducible schedule is worth more here than jitter.
pub(super) fn backoff_ms(attempt_count: u64) -> u64 {
    let exponent = u32::try_from(attempt_count.saturating_sub(1).min(20)).unwrap_or(20);
    (BASE_BACKOFF_MS << exponent).min(MAX_BACKOFF_MS)
}

/// Suppresses duplicate sends inside one Runtime and bounds retries when local scheduling storage fails.
///
/// It is in-memory and it expires. A crashed process leaves no lease behind, a stalled attempt
/// cannot pin work forever, and two holders at once change only how much network is wasted: the
/// Server's `(User, Operation ID)` table is what makes the effect happen once.
#[derive(Default)]
pub(crate) struct DispatchLeases {
    held: Mutex<HashMap<String, DispatchLeaseEntry>>,
}

struct DispatchLeaseEntry {
    registration: Arc<()>,
    expires_at: u64,
}

/// Releases only its own registration, unless the existing driver explicitly deferred it.
pub(crate) struct DispatchLease {
    leases: Arc<DispatchLeases>,
    operation_id: String,
    registration: Arc<()>,
    deferred: bool,
}

impl DispatchLeases {
    pub(crate) fn acquire(
        self: &Arc<Self>,
        operation_id: &str,
        now_ms: u64,
    ) -> Option<DispatchLease> {
        let mut held = self.held.lock().expect("dispatch lease lock poisoned");
        held.retain(|_, entry| entry.expires_at > now_ms);
        if held.contains_key(operation_id) {
            return None;
        }
        let registration = Arc::new(());
        held.insert(
            operation_id.to_owned(),
            DispatchLeaseEntry {
                registration: registration.clone(),
                expires_at: now_ms.saturating_add(DISPATCH_LEASE_MS),
            },
        );
        Some(DispatchLease {
            leases: Arc::clone(self),
            operation_id: operation_id.to_owned(),
            registration,
            deferred: false,
        })
    }

    fn deadline(&self, operation_id: &str) -> Option<u64> {
        self.held
            .lock()
            .expect("dispatch lease lock poisoned")
            .get(operation_id)
            .map(|entry| entry.expires_at)
    }
}

impl DispatchLease {
    fn defer_until(mut self, deadline: u64) -> bool {
        let mut held = self
            .leases
            .held
            .lock()
            .expect("dispatch lease lock poisoned");
        let Some(entry) = held
            .get_mut(&self.operation_id)
            .filter(|entry| Arc::ptr_eq(&entry.registration, &self.registration))
        else {
            return false;
        };
        entry.expires_at = deadline;
        self.deferred = true;
        true
    }
}

impl Drop for DispatchLease {
    fn drop(&mut self) {
        if self.deferred {
            return;
        }
        let mut held = self
            .leases
            .held
            .lock()
            .expect("dispatch lease lock poisoned");
        if held
            .get(&self.operation_id)
            .is_some_and(|entry| Arc::ptr_eq(&entry.registration, &self.registration))
        {
            held.remove(&self.operation_id);
        }
    }
}

/// What one scan of every Account's accepted work decided to do next.
pub(super) enum DispatchPass {
    /// Something was attempted or something durable moved. Read the Replica again.
    Progressed,
    /// Nothing is eligible and no clock can change that. Only an event can.
    Parked,
    /// Nothing is eligible yet, but Device time alone will make it eligible.
    WaitFor { milliseconds: u64 },
}

#[cfg(not(target_arch = "wasm32"))]
type VaultRetirementFuture<'a> =
    std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>>;
#[cfg(target_arch = "wasm32")]
type VaultRetirementFuture<'a> = std::pin::Pin<Box<dyn std::future::Future<Output = ()> + 'a>>;

/// One local cleanup attempt stays owned by the existing dispatch driver across unrelated wakes.
struct VaultRetirementAttempt<'a> {
    account_id: AccountId,
    work: VaultRetirementFuture<'a>,
}

fn poll_vault_retirement_attempts(
    active: &mut Vec<VaultRetirementAttempt<'_>>,
    context: &mut std::task::Context<'_>,
) -> std::task::Poll<()> {
    let mut progressed = false;
    let mut index = 0;
    while index < active.len() {
        if active[index].work.as_mut().poll(context).is_ready() {
            drop(active.swap_remove(index));
            progressed = true;
        } else {
            index += 1;
        }
    }
    if progressed {
        std::task::Poll::Ready(())
    } else {
        std::task::Poll::Pending
    }
}

/// What one attempt at one Operation left behind.
enum AttemptOutcome {
    /// Backoff moved, or the Server answered. Either way the next scan sees new durable truth.
    Progressed,
    /// This Account needs reauthentication. The Operation stays; the scan skips the Account.
    Parked,
    /// Local scheduling storage failed; retain this dispatch registration until the next attempt.
    RetryAfter { milliseconds: u64 },
}

/// The fence-safe authenticated send shared by Sync catch-up and the background dispatcher.
/// Semantic completion belongs to the caller; Bootstrap owns terminal Sync page progress.
enum ExactSendOutcome {
    Outcome(crate::replica::ObservedOutcome),
    IdentityReused,
    Deferred,
    RetryScheduled,
    /// The retry time could not be stored, so only memory can hold the next attempt back.
    RetryUnscheduled,
    Reauthenticate,
}

pub(super) struct ProductionOperationPort<'a> {
    runtime: &'a Runtime,
    account_id: AccountId,
    http: AuthHttpClient<'a>,
    session: tokio::sync::Mutex<CurrentSessionDocument>,
}

fn import_exchange<T>(
    result: Result<AuthenticatedOutcome<T>, RuntimeError>,
) -> Result<T, super::import_executor::ImportExecutorError> {
    match result {
        Ok(AuthenticatedOutcome::Ok(value)) => Ok(value),
        Ok(AuthenticatedOutcome::ReauthenticationRequired) => {
            Err(super::import_executor::ImportExecutorError::Unauthorized)
        }
        Ok(AuthenticatedOutcome::Transient) | Err(_) => {
            Err(super::import_executor::ImportExecutorError::Retryable)
        }
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
impl super::import_executor::ImportExecutorPort for ProductionOperationPort<'_> {
    async fn lookup(
        &self,
        operation: &OperationRecord,
    ) -> Result<
        Option<super::import_executor::ImportExchangeResponse>,
        super::import_executor::ImportExecutorError,
    > {
        let session = self.session.lock().await;
        import_exchange(
            self.http
                .fetch_operation_outcome(
                    session.token.as_ref(),
                    &operation.operation_id,
                    RequestCancellation::new(),
                )
                .await,
        )?
        .map(|value| {
            serde_json::to_vec(&value)
                .map(|body| super::import_executor::ImportExchangeResponse { status: 200, body })
                .map_err(|_| super::import_executor::ImportExecutorError::Retryable)
        })
        .transpose()
    }
    async fn post_exact(
        &self,
        operation: &OperationRecord,
    ) -> Result<
        super::import_executor::ImportExchangeResponse,
        super::import_executor::ImportExecutorError,
    > {
        let session = self.session.lock().await;
        let value = import_exchange(
            self.http
                .dispatch_operation(
                    session.token.as_ref(),
                    &operation.operation_id,
                    &operation.request,
                    RequestCancellation::new(),
                )
                .await,
        )?;
        Ok(super::import_executor::ImportExchangeResponse {
            status: value.status,
            body: value.body,
        })
    }
    async fn renew_session(&self) -> Result<(), super::import_executor::ImportExecutorError> {
        let mut session = self.session.lock().await;
        *session = self
            .runtime
            .renew_session(
                &self.account_id,
                &session,
                &self.http,
                RequestCancellation::new(),
            )
            .await
            .map_err(|error| match error.code {
                RuntimeErrorCode::AuthenticationRequired => {
                    super::import_executor::ImportExecutorError::Unauthorized
                }
                _ => super::import_executor::ImportExecutorError::Retryable,
            })?;
        Ok(())
    }
}

impl Runtime {
    /// Proves a lookup hint by replaying the exact accepted request while Sync owns the Account
    /// fence. This completes semantics without page progress; Bootstrap advances the terminal
    /// page Cursor only after every event succeeds.
    pub(super) async fn replay_lookup_hint_for_sync_fenced(
        &self,
        snapshot: &ReplicaSnapshot,
        operation: &OperationRecord,
        http: &AuthHttpClient<'_>,
        session: &mut CurrentSessionDocument,
        auth_budget: &mut OutcomeResolutionAuthBudget,
    ) -> CompletionResult {
        match self
            .send_exact_operation_fenced(snapshot, operation, http, session, auth_budget)
            .await
        {
            ExactSendOutcome::Outcome(outcome) => {
                self.complete_operation_fenced_with_auth_budget(
                    &snapshot.account_id,
                    operation,
                    outcome,
                    http,
                    session,
                    auth_budget,
                )
                .await
            }
            ExactSendOutcome::IdentityReused => {
                self.fail_account_module_fenced(&snapshot.account_id).await
            }
            ExactSendOutcome::Deferred
            | ExactSendOutcome::RetryScheduled
            | ExactSendOutcome::RetryUnscheduled => CompletionResult::Retry,
            ExactSendOutcome::Reauthenticate => CompletionResult::Reauthenticate,
        }
    }

    /// Sends the immutable accepted request under a caller-held Account execution fence.
    ///
    /// This is the sole exact-send Session-renewal and transport-classification policy. Failures
    /// move the durable Operation schedule here, before either caller decides how to continue.
    async fn send_exact_operation_fenced(
        &self,
        snapshot: &ReplicaSnapshot,
        operation: &OperationRecord,
        http: &AuthHttpClient<'_>,
        session: &mut CurrentSessionDocument,
        auth_budget: &mut OutcomeResolutionAuthBudget,
    ) -> ExactSendOutcome {
        let Ok(now_ms) = self.clock.now_ms() else {
            return ExactSendOutcome::Deferred;
        };
        if operation.scheduling.not_before_ms > now_ms {
            return ExactSendOutcome::Deferred;
        }

        let account_id = &snapshot.account_id;
        let cancellation = RequestCancellation::new();
        let mut answer = http
            .dispatch_operation(
                session.token.as_ref(),
                &operation.operation_id,
                &operation.request,
                cancellation.clone(),
            )
            .await;

        if matches!(answer, Ok(AuthenticatedOutcome::ReauthenticationRequired)) {
            if !auth_budget.consume_renewal() {
                self.persist_backoff(snapshot, operation).await;
                self.mark_reauthentication_required(account_id);
                return ExactSendOutcome::Reauthenticate;
            }
            match self
                .renew_session(account_id, session, http, cancellation.clone())
                .await
            {
                Ok(renewed) => {
                    *session = renewed;
                    answer = http
                        .dispatch_operation(
                            session.token.as_ref(),
                            &operation.operation_id,
                            &operation.request,
                            cancellation,
                        )
                        .await;
                }
                Err(error) if error.code == RuntimeErrorCode::AuthenticationRequired => {
                    self.persist_backoff(snapshot, operation).await;
                    self.mark_reauthentication_required(account_id);
                    return ExactSendOutcome::Reauthenticate;
                }
                Err(_) => {
                    return self.schedule_exact_retry(snapshot, operation).await;
                }
            }
        }

        match answer {
            Ok(AuthenticatedOutcome::Ok(response)) => {
                match self.read_dispatch_answer(operation, response.status, &response.body) {
                    SemanticAnswer::Outcome(outcome) => ExactSendOutcome::Outcome(outcome),
                    SemanticAnswer::IdentityReused => ExactSendOutcome::IdentityReused,
                    SemanticAnswer::Undecided | SemanticAnswer::Transient => {
                        self.schedule_exact_retry(snapshot, operation).await
                    }
                    SemanticAnswer::ReauthenticationRequired => ExactSendOutcome::Reauthenticate,
                }
            }
            Ok(AuthenticatedOutcome::ReauthenticationRequired) => {
                self.persist_backoff(snapshot, operation).await;
                self.mark_reauthentication_required(account_id);
                ExactSendOutcome::Reauthenticate
            }
            Ok(AuthenticatedOutcome::Transient) | Err(_) => {
                self.schedule_exact_retry(snapshot, operation).await
            }
        }
    }

    async fn schedule_exact_retry(
        &self,
        snapshot: &ReplicaSnapshot,
        operation: &OperationRecord,
    ) -> ExactSendOutcome {
        if self.persist_backoff(snapshot, operation).await {
            ExactSendOutcome::RetryScheduled
        } else {
            ExactSendOutcome::RetryUnscheduled
        }
    }

    /// Another attempt later. Without a stored retry time this dispatcher itself waits, so failing
    /// storage never turns one Operation into a busy loop.
    async fn retry_later(
        &self,
        snapshot: &ReplicaSnapshot,
        operation: &OperationRecord,
    ) -> AttemptOutcome {
        if self.persist_backoff(snapshot, operation).await {
            AttemptOutcome::Progressed
        } else {
            AttemptOutcome::RetryAfter {
                milliseconds: BASE_BACKOFF_MS,
            }
        }
    }

    /// The Runtime's only background loop: it owns every accepted Operation until an authoritative
    /// semantic outcome ends it.
    ///
    /// It is a plain future rather than a spawned task because the crate has no scheduler and must
    /// not acquire one: a Worker host drives it with the same `spawn_local` it already uses for
    /// observation delivery, and a native host drives it from its own executor. It returns when
    /// the Runtime closes, so a host owns its lifetime by owning the future.
    #[doc(hidden)]
    pub async fn run_operation_dispatch(self: Arc<Self>) {
        if self.auth_client_config.is_none() {
            // Unconfigured Runtime instances cannot install authenticated Accounts.
            return;
        }
        tokio::join!(
            self.run_dispatch_loop(),
            self.run_inactivity(),
            self.run_account_refresh(),
            self.run_native_authority_retirements()
        );
    }

    async fn run_dispatch_loop(&self) {
        let mut retirements = Vec::new();
        loop {
            let mut wake = std::pin::pin!(self.dispatch_wake.notified());
            wake.as_mut().enable();
            if self.is_closed() {
                return;
            }
            self.admit_vault_retirement_attempts(&mut retirements);
            let active_accounts = retirements
                .iter()
                .map(|attempt| attempt.account_id.clone())
                .collect();
            let mut scan = std::pin::pin!(self.scan_eligible_operations(false, &active_accounts));
            let mut retirement_completed = false;
            // A wake may add another Account's cleanup while ordinary HTTP is in flight. Keep
            // that exact dispatch future alive; a wake is not permission to cancel its request.
            let pass = loop {
                let mut changed = std::pin::pin!(self.dispatch_wake.notified());
                changed.as_mut().enable();
                if self.is_closed() {
                    return;
                }
                self.admit_vault_retirement_attempts(&mut retirements);
                let completed = std::future::poll_fn(|context| {
                    poll_vault_retirement_attempts(&mut retirements, context)
                });
                tokio::select! {
                    pass = &mut scan => break pass,
                    () = completed => retirement_completed = true,
                    () = changed => {},
                }
            };
            if self.is_closed() {
                return;
            }
            // The preserved scan excludes its original active retirement Accounts. Even a stale
            // cleanup attempt that another caller already finished must release that exclusion.
            // Its completion need not publish another wake, so scan fresh before parking.
            if retirement_completed || matches!(pass, DispatchPass::Progressed) {
                continue;
            }
            let retirement_deadline = self.admit_vault_retirement_attempts(&mut retirements);
            let retirement_wait = retirement_deadline.and_then(|deadline| {
                self.clock
                    .now_ms()
                    .ok()
                    .map(|now| deadline.saturating_sub(now))
            });
            let wait = match (pass, retirement_wait) {
                (DispatchPass::WaitFor { milliseconds }, Some(retirement)) => {
                    Some(milliseconds.min(retirement))
                }
                (DispatchPass::WaitFor { milliseconds }, None) => Some(milliseconds),
                (_, retirement) => retirement,
            };
            let completed = std::future::poll_fn(|context| {
                poll_vault_retirement_attempts(&mut retirements, context)
            });
            match wait {
                Some(milliseconds) => tokio::select! {
                    () = completed => {},
                    () = wake => {},
                    () = self.device_timer.sleep_ms(milliseconds) => {},
                },
                None => tokio::select! { () = completed => {}, () = wake => {} },
            }
        }
    }

    fn admit_vault_retirement_attempts<'a>(
        &'a self,
        active: &mut Vec<VaultRetirementAttempt<'a>>,
    ) -> Option<u64> {
        let now = self.clock.now_ms().ok()?;
        let mut earliest: Option<u64> = None;
        for snapshot in self.replica.snapshots() {
            if self.account_teardown_is_pending(&snapshot.account_id)
                || !self.has_vault_retirement_work(&snapshot)
                || active
                    .iter()
                    .any(|attempt| attempt.account_id == snapshot.account_id)
            {
                continue;
            }
            let deadline = self.vault_retirement_retry_deadline(&snapshot);
            if deadline > now {
                earliest = Some(earliest.map_or(deadline, |old| old.min(deadline)));
                continue;
            }
            active.push(VaultRetirementAttempt {
                account_id: snapshot.account_id.clone(),
                work: Box::pin(async move {
                    // Retain the failed attempt's existing backoff inside this same owner even if
                    // an initial storage failure prevented publication of a foreground proof.
                    match self.attempt_vault_retirement(snapshot).await {
                        DispatchPass::Progressed => {}
                        DispatchPass::WaitFor { milliseconds } => {
                            self.device_timer.sleep_ms(milliseconds).await
                        }
                        DispatchPass::Parked => self.device_timer.sleep_ms(BASE_BACKOFF_MS).await,
                    }
                }),
            });
        }
        earliest
    }

    async fn attempt_vault_retirement(&self, snapshot: ReplicaSnapshot) -> DispatchPass {
        let Ok(execution) = self.account_execution_lock(&snapshot.account_id) else {
            return DispatchPass::Parked;
        };
        let _execution = execution.lock().await;
        match self.resume_vault_retirements(&snapshot).await {
            Ok(()) => DispatchPass::Progressed,
            Err(_) => {
                if let Ok(now) = self.clock.now_ms() {
                    self.defer_vault_retirements(&snapshot, now.saturating_add(BASE_BACKOFF_MS));
                }
                DispatchPass::WaitFor {
                    milliseconds: BASE_BACKOFF_MS,
                }
            }
        }
    }

    /// Wakes the dispatcher because something that can change eligibility happened.
    pub(super) fn wake_dispatch(&self) {
        self.inactivity.wake.notify_waiters();
        self.dispatch_wake.notify_waiters();
        self.live_sync_wake.notify_waiters();
    }

    /// A usable Session exists again, so parked work can resume immediately instead of waiting for
    /// a timer that a parked Operation deliberately does not set.
    pub(super) fn note_session_available(&self, account_id: &AccountId) {
        self.clear_waiting_reason(account_id);
        self.device_revision.fetch_add(1, Ordering::SeqCst);
        self.wake_dispatch();
        self.publish_all_unless_closed();
    }

    /// Finds the first Operation this Device may send right now, and says what to do afterwards.
    #[cfg(test)]
    pub(super) async fn dispatch_eligible_operations(&self) -> DispatchPass {
        self.scan_eligible_operations(true, &HashSet::new()).await
    }

    fn dispatch_account_is_eligible(&self, captured: &ReplicaSnapshot) -> bool {
        let Some(current) = self.replica.snapshot(&captured.account_id) else {
            return false;
        };
        current.incarnation == captured.incarnation
            && current.user_id == captured.user_id
            && current.lock_epoch == captured.lock_epoch
            && current.failure.is_none()
            && self.completion_scope_is_current(&current)
            && !self.has_vault_retirement_work(&current)
            && self
                .waiting_reasons
                .lock()
                .expect("waiting reason lock poisoned")
                .get(&current.account_id)
                != Some(&AccountWaitingReason::ReauthenticationRequired)
    }

    async fn scan_eligible_operations(
        &self,
        drive_retirements: bool,
        active_retirements: &HashSet<AccountId>,
    ) -> DispatchPass {
        let Ok(now_ms) = self.clock.now_ms() else {
            return DispatchPass::Parked;
        };
        let mut earliest: Option<u64> = None;
        let mut leased_elsewhere = false;
        'accounts: for captured in self.replica.snapshots() {
            // Earlier Accounts can await HTTP while another Account gains a physical retirement
            // journal. Read that Account again at admission instead of relying on the old scan.
            let Some(snapshot) = self.replica.snapshot(&captured.account_id) else {
                continue;
            };
            if snapshot.incarnation != captured.incarnation {
                continue;
            }
            if active_retirements.contains(&snapshot.account_id) {
                continue;
            }
            // Visibility retirement is local work, independent of Session availability and of
            // whether any accepted Operation remains. It must precede ordinary dispatch.
            if !self.account_teardown_is_pending(&snapshot.account_id)
                && self.has_vault_retirement_work(&snapshot)
            {
                if !drive_retirements {
                    continue;
                }
                let deadline = self.vault_retirement_retry_deadline(&snapshot);
                if deadline > now_ms {
                    earliest = Some(earliest.map_or(deadline, |current| current.min(deadline)));
                    continue;
                }
                match self.attempt_vault_retirement(snapshot).await {
                    DispatchPass::Progressed => return DispatchPass::Progressed,
                    DispatchPass::WaitFor { milliseconds } => {
                        let deadline = now_ms.saturating_add(milliseconds);
                        earliest = Some(earliest.map_or(deadline, |current| current.min(deadline)));
                    }
                    DispatchPass::Parked => {}
                }
                continue;
            }
            if (snapshot.operations.is_empty() && snapshot.cross_account_moves.is_empty())
                || !self.dispatch_account_is_eligible(&snapshot)
            {
                continue;
            }
            let mut account_earliest: Option<u64> = None;
            let mut account_leased_elsewhere = false;
            for workflow in &snapshot.cross_account_moves {
                use crate::replica::{CrossAccountMoveDisposition, CrossAccountMoveStage};
                if matches!(
                    workflow.stage,
                    CrossAccountMoveStage::Completed | CrossAccountMoveStage::Rejected
                ) || matches!(
                    workflow.disposition,
                    CrossAccountMoveDisposition::Blocked { .. }
                ) {
                    continue;
                }
                if workflow.scheduling.not_before_ms > now_ms {
                    let deadline = workflow.scheduling.not_before_ms;
                    account_earliest =
                        Some(account_earliest.map_or(deadline, |current| current.min(deadline)));
                    continue;
                }
                let Some(lease) = self.dispatch_leases.acquire(&workflow.operation_id, now_ms)
                else {
                    account_leased_elsewhere = true;
                    if let Some(deadline) = self.dispatch_leases.deadline(&workflow.operation_id) {
                        account_earliest = Some(
                            account_earliest.map_or(deadline, |current| current.min(deadline)),
                        );
                    }
                    continue;
                };
                match self
                    .dispatch_cross_account_move(&snapshot, &workflow.operation_id)
                    .await
                {
                    DispatchPass::Progressed => return DispatchPass::Progressed,
                    DispatchPass::Parked => drop(lease),
                    DispatchPass::WaitFor { milliseconds } => {
                        let deadline = self
                            .clock
                            .now_ms()
                            .unwrap_or(now_ms)
                            .saturating_add(milliseconds);
                        lease.defer_until(deadline);
                        account_earliest = Some(
                            account_earliest.map_or(deadline, |current| current.min(deadline)),
                        );
                    }
                }
            }
            for operation in &snapshot.operations {
                if !self.dispatch_account_is_eligible(&snapshot) {
                    continue 'accounts;
                }
                if operation.scheduling.not_before_ms > now_ms {
                    account_earliest = Some(
                        account_earliest.map_or(operation.scheduling.not_before_ms, |current| {
                            current.min(operation.scheduling.not_before_ms)
                        }),
                    );
                    continue;
                }
                let Some(lease) = self
                    .dispatch_leases
                    .acquire(&operation.operation_id, now_ms)
                else {
                    account_leased_elsewhere = true;
                    if let Some(deadline) = self.dispatch_leases.deadline(&operation.operation_id) {
                        account_earliest = Some(
                            account_earliest.map_or(deadline, |current| current.min(deadline)),
                        );
                    }
                    continue;
                };
                match self.attempt_dispatch(&snapshot, operation).await {
                    AttemptOutcome::Progressed => {
                        drop(lease);
                        return DispatchPass::Progressed;
                    }
                    AttemptOutcome::Parked => {
                        drop(lease);
                        // A selective Import fence must not starve another Vault or Account.
                        // Continue this finite scan; never report progress merely to retry it.
                    }
                    AttemptOutcome::RetryAfter { milliseconds } => {
                        let deadline = self
                            .clock
                            .now_ms()
                            .unwrap_or(now_ms)
                            .saturating_add(milliseconds);
                        lease.defer_until(deadline);
                        account_earliest = Some(
                            account_earliest.map_or(deadline, |current| current.min(deadline)),
                        );
                    }
                }
            }
            // An awaited attempt may have parked the whole Account. Its stale deadlines
            // cannot schedule a wake; other Accounts keep their own eligible deadlines.
            if self.dispatch_account_is_eligible(&snapshot) {
                if let Some(deadline) = account_earliest {
                    earliest = Some(earliest.map_or(deadline, |current| current.min(deadline)));
                }
                leased_elsewhere |= account_leased_elsewhere;
            }
        }
        match earliest {
            Some(deadline) => DispatchPass::WaitFor {
                milliseconds: deadline.saturating_sub(now_ms).max(1),
            },
            None if leased_elsewhere => DispatchPass::WaitFor {
                milliseconds: DISPATCH_LEASE_MS,
            },
            None => DispatchPass::Parked,
        }
    }

    /// Replays one Operation's immutable bytes against the Session that is current right now.
    ///
    /// Every exit either moves durable backoff, parks the Account on a Session, or records that
    /// the Server already holds an answer. That is what keeps the loop from spinning.
    async fn attempt_dispatch(
        &self,
        snapshot: &ReplicaSnapshot,
        operation: &OperationRecord,
    ) -> AttemptOutcome {
        if operation.kind != OperationKind::FinalizeTeamLeaveRotationPlans
            && operation
                .touches_vaults(&snapshot.rotation_fenced_vault_ids())
                .unwrap_or(true)
        {
            return AttemptOutcome::Parked;
        }
        if operation.kind == OperationKind::ImportItems {
            return self.attempt_import_dispatch(snapshot, operation).await;
        }
        let account_id = snapshot.account_id.clone();
        let expected_incarnation = snapshot.incarnation.clone();
        let execution_lock = match self.account_execution_lock(&account_id) {
            Ok(lock) => lock,
            Err(_) => return AttemptOutcome::Parked,
        };
        let _execution_guard = execution_lock.lock().await;
        if self.is_closed() || self.account_teardown_is_pending(&account_id) {
            return AttemptOutcome::Parked;
        }
        let Some(snapshot) = self.replica.snapshot(&account_id) else {
            return AttemptOutcome::Progressed;
        };
        if snapshot.incarnation != expected_incarnation {
            return AttemptOutcome::Progressed;
        }
        let Some(operation) = snapshot
            .operations
            .iter()
            .find(|candidate| candidate.operation_id == operation.operation_id)
            .cloned()
        else {
            return AttemptOutcome::Progressed;
        };
        let rotation_fenced = snapshot.rotation_fenced_vault_ids();
        if operation.kind != OperationKind::FinalizeTeamLeaveRotationPlans
            && operation.touches_vaults(&rotation_fenced).unwrap_or(true)
        {
            return AttemptOutcome::Parked;
        }
        let Ok(now_ms) = self.clock.now_ms() else {
            return AttemptOutcome::Parked;
        };
        if operation.scheduling.not_before_ms > now_ms {
            return AttemptOutcome::Progressed;
        }
        let account_id = &snapshot.account_id;
        let Some(auth_config) = self.auth_client_config.clone() else {
            return AttemptOutcome::Parked;
        };
        let metadata = match self
            .platform_storage
            .load_account_metadata(account_id, &snapshot.incarnation)
            .await
        {
            Ok(Some(metadata)) => metadata,
            Ok(None) => {
                self.mark_reauthentication_required(account_id);
                return AttemptOutcome::Parked;
            }
            Err(_) => {
                return self.retry_later(&snapshot, &operation).await;
            }
        };
        let session = match self
            .effective_session(account_id, &snapshot.incarnation)
            .await
        {
            Ok(Some(session)) => session,
            // No Session is the same answer as an unrenewable one: preserve the Operation and say
            // what the Account is waiting for.
            Ok(None) => {
                self.mark_reauthentication_required(account_id);
                return AttemptOutcome::Parked;
            }
            Err(_) => {
                return self.retry_later(&snapshot, &operation).await;
            }
        };
        let http = match AuthHttpClient::new(
            &self.http_transport,
            &metadata.normalized_server_url,
            metadata.insecure_transport_confirmed,
            auth_config,
        ) {
            Ok(http) => http,
            Err(_) => {
                return self.retry_later(&snapshot, &operation).await;
            }
        };
        self.send_with_session(&snapshot, &operation, &http, session)
            .await
    }

    pub(super) async fn dispatch_rotation_once(&self, account_id: &AccountId, operation_id: &str) {
        let Some(snapshot) = self.replica.snapshot(account_id) else {
            return;
        };
        let Some(operation) = snapshot
            .operations
            .iter()
            .find(|record| record.operation_id == operation_id && record.kind.is_rotation())
            .cloned()
        else {
            return;
        };
        let Ok(now_ms) = self.clock.now_ms() else {
            return;
        };
        let Some(lease) = self.dispatch_leases.acquire(operation_id, now_ms) else {
            return;
        };
        let _ = self.attempt_dispatch(&snapshot, &operation).await;
        drop(lease);
        self.wake_dispatch();
    }

    async fn attempt_import_dispatch(
        &self,
        snapshot: &ReplicaSnapshot,
        operation: &OperationRecord,
    ) -> AttemptOutcome {
        let account_id = snapshot.account_id.clone();
        let Some(auth_config) = self.auth_client_config.clone() else {
            return AttemptOutcome::Parked;
        };
        let metadata = match self
            .platform_storage
            .load_account_metadata(&account_id, &snapshot.incarnation)
            .await
        {
            Ok(Some(metadata)) => metadata,
            Ok(None) => {
                self.mark_reauthentication_required(&account_id);
                return AttemptOutcome::Parked;
            }
            Err(_) => {
                return if self.persist_backoff(snapshot, operation).await {
                    AttemptOutcome::Progressed
                } else {
                    AttemptOutcome::Parked
                };
            }
        };
        let session = match self
            .effective_session(&account_id, &snapshot.incarnation)
            .await
        {
            Ok(Some(session)) => session,
            Ok(None) => {
                self.mark_reauthentication_required(&account_id);
                return AttemptOutcome::Parked;
            }
            Err(_) => {
                return if self.persist_backoff(snapshot, operation).await {
                    AttemptOutcome::Progressed
                } else {
                    AttemptOutcome::Parked
                };
            }
        };
        let http = match AuthHttpClient::new(
            &self.http_transport,
            &metadata.normalized_server_url,
            metadata.insecure_transport_confirmed,
            auth_config,
        ) {
            Ok(http) => http,
            Err(_) => {
                return if self.persist_backoff(snapshot, operation).await {
                    AttemptOutcome::Progressed
                } else {
                    AttemptOutcome::Parked
                };
            }
        };
        let port = ProductionOperationPort {
            runtime: self,
            account_id: account_id.clone(),
            http,
            session: tokio::sync::Mutex::new(session),
        };
        match self
            .drive_import_executor_cycle(&account_id, &operation.operation_id, &port)
            .await
        {
            Ok(
                super::import_executor::ImportExecutorPass::Completed
                | super::import_executor::ImportExecutorPass::RetryScheduled,
            ) => AttemptOutcome::Progressed,
            Ok(
                super::import_executor::ImportExecutorPass::ParkedFenced
                | super::import_executor::ImportExecutorPass::ReauthenticationRequired,
            ) => AttemptOutcome::Parked,
            Err(error) => match error.code {
                RuntimeErrorCode::InvariantViolation => {
                    self.fail_import_dispatch(snapshot, operation).await
                }
                RuntimeErrorCode::AuthenticationRequired
                | RuntimeErrorCode::AuthenticationUnavailable => {
                    self.mark_reauthentication_required(&account_id);
                    AttemptOutcome::Parked
                }
                RuntimeErrorCode::RuntimeClosed
                | RuntimeErrorCode::Cancelled
                | RuntimeErrorCode::AccountMissing
                | RuntimeErrorCode::AccountFailed => AttemptOutcome::Parked,
                _ => {
                    if self.persist_backoff(snapshot, operation).await {
                        AttemptOutcome::Progressed
                    } else {
                        AttemptOutcome::Parked
                    }
                }
            },
        }
    }

    async fn fail_import_dispatch(
        &self,
        snapshot: &ReplicaSnapshot,
        operation: &OperationRecord,
    ) -> AttemptOutcome {
        let Ok(execution_lock) = self.account_execution_lock(&snapshot.account_id) else {
            return AttemptOutcome::Parked;
        };
        let _execution_guard = execution_lock.lock().await;
        // The executor released execution before returning its local error. Never apply that
        // error to authority accepted in the meantime, and retry a failed failure write normally.
        self.fail_dispatch_at_snapshot(snapshot, operation).await
    }

    async fn send_with_session(
        &self,
        snapshot: &ReplicaSnapshot,
        operation: &OperationRecord,
        http: &AuthHttpClient<'_>,
        mut session: CurrentSessionDocument,
    ) -> AttemptOutcome {
        let account_id = &snapshot.account_id;
        let mut auth_budget = OutcomeResolutionAuthBudget::default();

        // Lookup safely handles both an undecided attempt and an answer this Device never saw;
        // replay below proves the exact immutable request in either case.
        if operation.scheduling.attempt_count > 0 {
            match self
                .lookup_operation_outcome(
                    account_id,
                    operation,
                    http,
                    &mut session,
                    &mut auth_budget,
                )
                .await
            {
                // Lookup carries no request fingerprint. Replay the exact immutable request
                // for every kind: matching bytes replay the retained result; identity reuse
                // answers 422 without another semantic effect.
                SemanticAnswer::Outcome(_) => {}
                SemanticAnswer::IdentityReused => {
                    return self.fail_dispatch_at_snapshot(snapshot, operation).await;
                }
                // Nothing was decided yet, so the identical bytes still have to go.
                SemanticAnswer::Undecided => {}
                SemanticAnswer::Transient => return self.retry_later(snapshot, operation).await,
                SemanticAnswer::ReauthenticationRequired => return AttemptOutcome::Parked,
            }
        }

        match self
            .send_exact_operation_fenced(snapshot, operation, http, &mut session, &mut auth_budget)
            .await
        {
            ExactSendOutcome::Outcome(outcome) => {
                self.finish_operation(
                    snapshot,
                    operation,
                    outcome,
                    http,
                    &mut session,
                    &mut auth_budget,
                )
                .await
            }
            ExactSendOutcome::IdentityReused => {
                self.fail_dispatch_at_snapshot(snapshot, operation).await
            }
            ExactSendOutcome::Deferred | ExactSendOutcome::RetryScheduled => {
                AttemptOutcome::Progressed
            }
            ExactSendOutcome::RetryUnscheduled => AttemptOutcome::RetryAfter {
                milliseconds: BASE_BACKOFF_MS,
            },
            ExactSendOutcome::Reauthenticate => AttemptOutcome::Parked,
        }
    }

    async fn fail_dispatch_at_snapshot(
        &self,
        snapshot: &ReplicaSnapshot,
        operation: &OperationRecord,
    ) -> AttemptOutcome {
        match self.fail_account_module_at_snapshot(snapshot).await {
            CompletionResult::Retry if self.completion_scope_is_current(snapshot) => {
                if self.persist_backoff(snapshot, operation).await {
                    AttemptOutcome::Progressed
                } else {
                    AttemptOutcome::Parked
                }
            }
            _ => AttemptOutcome::Parked,
        }
    }

    /// Completes one Operation on an authoritative outcome, or schedules another try.
    ///
    /// A reconciliation that cannot commit is exactly as durable as a failed send: the Operation,
    /// its immutable request, any overlay, and prior authority remain unchanged, with no receipt
    /// retained. Durable scheduling or reauthentication decides when this Device looks again.
    async fn finish_operation(
        &self,
        snapshot: &ReplicaSnapshot,
        operation: &OperationRecord,
        outcome: crate::replica::ObservedOutcome,
        http: &AuthHttpClient<'_>,
        session: &mut CurrentSessionDocument,
        auth_budget: &mut OutcomeResolutionAuthBudget,
    ) -> AttemptOutcome {
        match self
            .complete_operation_fenced_with_auth_budget(
                &snapshot.account_id,
                operation,
                outcome,
                http,
                session,
                auth_budget,
            )
            .await
        {
            CompletionResult::Completed => AttemptOutcome::Progressed,
            CompletionResult::Retry => self.retry_later(snapshot, operation).await,
            CompletionResult::Reauthenticate | CompletionResult::Failed => AttemptOutcome::Parked,
        }
    }

    /// Moves the only two things an attempt is allowed to move.
    ///
    /// The whole record travels so the Replica can refuse any commit that would change the
    /// immutable half, and a rejected or fenced commit simply leaves the durable schedule alone.
    pub(super) async fn persist_backoff(
        &self,
        snapshot: &ReplicaSnapshot,
        operation: &OperationRecord,
    ) -> bool {
        let Ok(now_ms) = self.clock.now_ms() else {
            return false;
        };
        let attempt_count = operation.scheduling.attempt_count.saturating_add(1);
        let rescheduled = OperationRecord {
            scheduling: OperationSchedulingState {
                attempt_count,
                not_before_ms: now_ms.saturating_add(backoff_ms(attempt_count)),
            },
            ..operation.clone()
        };
        let result = self
            .replica
            .execute_recomputing(GuardedCommitPlan::new(
                snapshot.account_id.clone(),
                snapshot.incarnation.clone(),
                snapshot.revision,
                snapshot.lock_epoch,
                vec![PlanMutation::RescheduleOperation(rescheduled)],
            ))
            .await;
        if let Ok(RecomputedPlanResult::Applied { snapshot }) = result {
            let publication = self.publication.lock().expect("publication lock poisoned");
            self.replica.cache(snapshot);
            self.device_revision.fetch_add(1, Ordering::SeqCst);
            drop(publication);
            self.publish_all_unless_closed();
            true
        } else {
            false
        }
    }

    /// Sends a record a test captured earlier, which is what a second Runtime holding the same
    /// accepted work would send: identical bytes, identical identity, no shared local state.
    #[cfg(test)]
    pub(crate) async fn dispatch_captured_ignoring_lease(
        &self,
        snapshot: &ReplicaSnapshot,
        operation: &OperationRecord,
    ) {
        let _ = self.attempt_dispatch(snapshot, operation).await;
    }

    /// Sends one Operation as if this Runtime held its lease, so a test can put two senders on the
    /// same accepted work and watch the Server, not the lease, decide what happens.
    #[cfg(test)]
    pub(crate) async fn dispatch_once_ignoring_lease(
        &self,
        account_id: &AccountId,
        operation_id: &str,
    ) {
        let Some(snapshot) = self.replica.snapshot(account_id) else {
            return;
        };
        let Some(operation) = snapshot
            .operations
            .iter()
            .find(|candidate| candidate.operation_id == operation_id)
            .cloned()
        else {
            return;
        };
        let _ = self.attempt_dispatch(&snapshot, &operation).await;
    }

    /// Exercises one Share dispatch deterministically without running the background loop.
    #[cfg(test)]
    pub(crate) async fn dispatch_create_share_once_for_test(
        &self,
        account_id: &AccountId,
        operation_id: &str,
    ) {
        let Some(snapshot) = self.replica.snapshot(account_id) else {
            return;
        };
        let Some(operation) = snapshot
            .operations
            .iter()
            .find(|candidate| {
                candidate.operation_id == operation_id
                    && candidate.kind == OperationKind::CreateShare
            })
            .cloned()
        else {
            return;
        };
        let _ = self.attempt_dispatch(&snapshot, &operation).await;
    }
}
