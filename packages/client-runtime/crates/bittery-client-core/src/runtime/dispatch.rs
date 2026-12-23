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

use super::changes::AccountScope;
use super::outcome::{read_dispatch_answer, OutcomeResolutionAuthBudget, SemanticAnswer};
use super::*;
use crate::{replica::OperationSchedulingState, AccountId};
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

/// What one attempt at one Operation left behind.
enum AttemptOutcome {
    /// Something was stored. The next scan sees it.
    Progressed,
    /// Only an event can change that.
    Parked,
    /// The retry time could not be stored, so only memory can hold the next attempt back.
    RetryAfter { milliseconds: u64 },
}

impl Runtime {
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

    async fn closing(&self) {
        loop {
            let mut wake = std::pin::pin!(self.dispatch_wake.notified());
            wake.as_mut().enable();
            if self.is_closed() {
                return;
            }
            wake.await;
        }
    }

    async fn run_dispatch_loop(&self) {
        loop {
            let mut wake = std::pin::pin!(self.dispatch_wake.notified());
            wake.as_mut().enable();
            if self.is_closed() {
                return;
            }
            let pass = tokio::select! {
                pass = self.dispatch_eligible_operations() => pass,
                () = self.closing() => return,
            };
            match pass {
                DispatchPass::Progressed => {}
                DispatchPass::WaitFor { milliseconds } => tokio::select! {
                    () = wake => {},
                    () = self.device_timer.sleep_ms(milliseconds) => {},
                },
                DispatchPass::Parked => wake.await,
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

    fn dispatch_account_is_eligible(&self, state: &AccountState) -> bool {
        let account_id = &state.account_id;
        !self.is_closed()
            && state.failure.is_none()
            && !self.account_teardown_is_pending(account_id)
            && !self.account_access_retirement_is_pending(account_id)
            && !self
                .lock_epoch_pending
                .lock()
                .expect("pending lock epoch lock poisoned")
                .contains_key(account_id)
            && self
                .waiting_reasons
                .lock()
                .expect("waiting reason lock poisoned")
                .get(account_id)
                != Some(&AccountWaitingReason::ReauthenticationRequired)
    }

    /// Refused work waits for the keys of an unlocked Account, for the refresh that brings the new
    /// one, and until that one is confirmed.
    fn can_be_attempted(&self, state: &AccountState, operation: &OperationRecord) -> bool {
        let vault = state.vault(operation.vault_id());
        !operation.superseded
            || (!state.needs_refresh
                && vault.is_none_or(|vault| state.is_key_confirmed(vault))
                && self
                    .copy_live_vault_key_material(&state.account_id, &state.incarnation)
                    .is_some())
    }

    /// Sends the first Operation this Device may send right now, and says what to do afterwards.
    pub(super) async fn dispatch_eligible_operations(&self) -> DispatchPass {
        let Ok(now_ms) = self.clock.now_ms() else {
            return DispatchPass::Parked;
        };
        let mut earliest: Option<u64> = None;
        let mut wait_until = |deadline: u64| {
            earliest = Some(earliest.map_or(deadline, |current| current.min(deadline)));
        };
        for account in self.replica.snapshots() {
            let account_id = &account.account_id;
            for operation in account.waiting() {
                // An earlier attempt may have changed the Account, so it is read again.
                let Some(state) = self.replica.snapshot(account_id) else {
                    break;
                };
                if !self.dispatch_account_is_eligible(&state) {
                    break;
                }
                let operation_id = operation.operation_id.as_str();
                let Some(operation) = state.operation(operation_id) else {
                    continue;
                };
                if operation.rejected.is_some() || !self.can_be_attempted(&state, operation) {
                    continue;
                }
                if operation.scheduling.not_before_ms > now_ms {
                    wait_until(operation.scheduling.not_before_ms);
                    continue;
                }
                let Some(lease) = self.dispatch_leases.acquire(operation_id, now_ms) else {
                    let deadline = self.dispatch_leases.deadline(operation_id);
                    wait_until(deadline.unwrap_or(now_ms.saturating_add(DISPATCH_LEASE_MS)));
                    continue;
                };
                match self.attempt_dispatch(account_id, operation_id).await {
                    AttemptOutcome::Progressed => return DispatchPass::Progressed,
                    AttemptOutcome::Parked => {}
                    AttemptOutcome::RetryAfter { milliseconds } => {
                        let now_ms = self.clock.now_ms().unwrap_or(now_ms);
                        let deadline = now_ms.saturating_add(milliseconds);
                        lease.defer_until(deadline);
                        wait_until(deadline);
                    }
                }
            }
        }
        match earliest {
            Some(deadline) => DispatchPass::WaitFor {
                milliseconds: deadline.saturating_sub(now_ms).max(1),
            },
            None => DispatchPass::Parked,
        }
    }

    /// Sends the exact bytes of one Operation and stores what the Server decided.
    async fn attempt_dispatch(&self, account_id: &AccountId, operation_id: &str) -> AttemptOutcome {
        let Ok(execution_lock) = self.account_execution_lock(account_id) else {
            return AttemptOutcome::Parked;
        };
        let _execution_guard = execution_lock.lock().await;
        // Another tab may have sent it while this one waited.
        let _turn = self.take_turn(account_id).await;
        let Some(state) = self.replica.snapshot(account_id) else {
            return AttemptOutcome::Progressed;
        };
        let Some(operation) = state.operation(operation_id) else {
            return AttemptOutcome::Progressed;
        };
        let Ok(now_ms) = self.clock.now_ms() else {
            return AttemptOutcome::Parked;
        };
        if !self.dispatch_account_is_eligible(&state) {
            return AttemptOutcome::Parked;
        }
        if operation.rejected.is_some() || operation.scheduling.not_before_ms > now_ms {
            return AttemptOutcome::Progressed;
        }
        let scope = AccountScope::from(&state);
        let result = if operation.superseded {
            self.attempt_reseal(&scope, operation_id).await
        } else {
            self.send(&scope, operation).await
        };
        match result {
            Ok(outcome) => outcome,
            Err(error) if error.code == RuntimeErrorCode::AuthenticationRequired => {
                self.mark_reauthentication_required(account_id);
                AttemptOutcome::Parked
            }
            Err(_) => self.retry_later(&scope, operation_id).await,
        }
    }

    async fn send(
        &self,
        scope: &AccountScope,
        operation: &OperationRecord,
    ) -> Result<AttemptOutcome, RuntimeError> {
        let account_id = &scope.account_id;
        let session_required = || {
            RuntimeError::new(
                RuntimeErrorCode::AuthenticationRequired,
                "no Session is left",
            )
        };
        let metadata = self
            .platform_storage
            .load_account_metadata(account_id, &scope.incarnation)
            .await?
            .ok_or_else(session_required)?;
        let mut session = self
            .effective_session(account_id, &scope.incarnation)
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
        let mut renewal = OutcomeResolutionAuthBudget::default();
        // An earlier attempt may have been decided. Asking costs one read, and the same bytes prove
        // afterwards that the decision is about them.
        let mut answer = SemanticAnswer::Undecided;
        if operation.scheduling.attempt_count > 0 {
            answer = self
                .lookup_operation_outcome(account_id, operation, &http, &mut session, &mut renewal)
                .await;
        }
        if matches!(
            answer,
            SemanticAnswer::Undecided | SemanticAnswer::Decided(_)
        ) {
            let http = &http;
            let sent = self
                .with_renewal(
                    account_id,
                    http,
                    &mut session,
                    &mut renewal,
                    |token| async move {
                        let (id, request) = (&operation.operation_id, &operation.request);
                        http.dispatch_operation(&token, id, request, RequestCancellation::new())
                            .await
                    },
                )
                .await?;
            answer = match sent {
                Some(answer) => read_dispatch_answer(operation, answer.status, &answer.body),
                None => SemanticAnswer::Transient,
            };
        }
        match answer {
            SemanticAnswer::Decided(outcome) => {
                self.complete_operation(
                    scope,
                    operation,
                    outcome,
                    &http,
                    &mut session,
                    &mut renewal,
                )
                .await?;
                Ok(AttemptOutcome::Progressed)
            }
            SemanticAnswer::IdentityReused => {
                self.stop_account(scope).await?;
                Ok(AttemptOutcome::Parked)
            }
            SemanticAnswer::ReauthenticationRequired => Err(session_required()),
            SemanticAnswer::Undecided | SemanticAnswer::Transient => {
                Ok(self.retry_later(scope, &operation.operation_id).await)
            }
        }
    }

    /// Seals refused work again, so that the next pass sends it as new work. It waits while the
    /// Account is locked or a refresh is due; the end of the refresh wakes the dispatcher.
    async fn attempt_reseal(
        &self,
        scope: &AccountScope,
        operation_id: &str,
    ) -> Result<AttemptOutcome, RuntimeError> {
        let material = self.copy_live_vault_key_material(&scope.account_id, &scope.incarnation);
        let is_due = self
            .replica
            .snapshot(&scope.account_id)
            .is_some_and(|state| state.needs_refresh);
        if material.is_none() || is_due {
            return Ok(AttemptOutcome::Parked);
        }
        let now_ms = self.clock.now_ms()?;
        self.change_account(scope, |state| {
            self.seal_waiting_work_again(state, material.as_ref());
            let is_unchanged = |operation: &OperationRecord| operation.superseded;
            if state.operation(operation_id).is_some_and(is_unchanged) {
                // Refused for a newer key that this Device has not seen. The delay keeps a Server
                // that contradicts itself from starting one refresh after the other.
                state.change_waiting(operation_id, |operation| reschedule(operation, now_ms));
                state.needs_refresh = true;
            }
            Ok(())
        })
        .await?;
        self.live_sync_wake.notify_waiters();
        Ok(AttemptOutcome::Progressed)
    }

    /// Another attempt later. Without a stored retry time this dispatcher itself waits, so failing
    /// storage never turns one Operation into a busy loop.
    async fn retry_later(&self, scope: &AccountScope, operation_id: &str) -> AttemptOutcome {
        let stored = match self.clock.now_ms() {
            Ok(now_ms) => {
                self.change_account(scope, |state| {
                    state.change_waiting(operation_id, |operation| reschedule(operation, now_ms));
                    Ok(())
                })
                .await
            }
            Err(error) => Err(error),
        };
        match stored {
            Ok(()) => AttemptOutcome::Progressed,
            Err(_) => AttemptOutcome::RetryAfter {
                milliseconds: BASE_BACKOFF_MS,
            },
        }
    }

    /// Sends one Operation as if this Runtime held its lease, so a test can put two senders on the
    /// same accepted work and watch the Server, not the lease, decide what happens.
    #[cfg(test)]
    pub(crate) async fn dispatch_once_ignoring_lease(
        &self,
        account_id: &AccountId,
        operation_id: &str,
    ) {
        let _ = self.attempt_dispatch(account_id, operation_id).await;
    }
}

fn reschedule(operation: &mut OperationRecord, now_ms: u64) {
    let attempt_count = operation.scheduling.attempt_count.saturating_add(1);
    operation.scheduling = OperationSchedulingState {
        attempt_count,
        not_before_ms: now_ms.saturating_add(backoff_ms(attempt_count)),
    };
}
