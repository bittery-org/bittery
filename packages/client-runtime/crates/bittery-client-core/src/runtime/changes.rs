//! The one way in which the Runtime changes an Account: store it, then show it.
use super::session::Ended;
use super::*;
use crate::replica::{AccountState, OperationRecord};

/// The Account as a caller found it. A change is refused when it was locked or replaced since.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct AccountScope {
    pub(super) account_id: AccountId,
    pub(super) incarnation: crate::Incarnation,
    pub(super) lock_epoch: u64,
}

impl From<&AccountState> for AccountScope {
    fn from(state: &AccountState) -> Self {
        Self {
            account_id: state.account_id.clone(),
            incarnation: state.incarnation.clone(),
            lock_epoch: state.lock_epoch,
        }
    }
}

impl From<&Arc<AccountState>> for AccountScope {
    fn from(state: &Arc<AccountState>) -> Self {
        Self::from(state.as_ref())
    }
}

impl AccountScope {
    pub(super) fn covers(&self, state: &AccountState) -> bool {
        state.incarnation == self.incarnation && state.lock_epoch == self.lock_epoch
    }

    pub(super) fn require(&self, state: &AccountState) -> Result<(), RuntimeError> {
        if self.covers(state) {
            return Ok(());
        }
        Err(RuntimeError::new(
            RuntimeErrorCode::AuthenticationRequired,
            "the Account was locked or replaced meanwhile",
        ))
    }
}

/// Work the Device has taken responsibility for.
pub(super) struct AcceptedWork<T> {
    pub(super) operation_id: String,
    pub(super) replica_revision: u64,
    pub(super) value: T,
}

impl Runtime {
    /// Stores a change and shows it.
    pub(super) async fn change_account<T>(
        &self,
        scope: &AccountScope,
        change: impl FnMut(&mut AccountState) -> Result<T, RuntimeError>,
    ) -> Result<T, RuntimeError> {
        self.change_and_end(scope, change).await.0
    }

    /// Also answers what ended with the change, for a caller that waits until nothing of it is left.
    pub(super) async fn change_and_end<T>(
        &self,
        scope: &AccountScope,
        mut change: impl FnMut(&mut AccountState) -> Result<T, RuntimeError>,
    ) -> (Result<T, RuntimeError>, Ended) {
        if let Err(error) = self.ensure_not_closed() {
            return (Err(error), Ended::default());
        }
        let mark = || {
            let state = self.replica.snapshot(&scope.account_id);
            state.map(|state| (state.incarnation.clone(), state.revision))
        };
        let before = mark();
        let changed = self.replica.update(&scope.account_id, |state| {
            scope.require(state)?;
            change(state)
        });
        let changed = changed.await;
        if before == mark() {
            return (changed, Ended::default());
        }
        // Also when it was refused: then another tab stored something, maybe a Lock.
        let ended = self.follow_stored(&scope.account_id);
        self.publish_change();
        (changed, ended)
    }

    /// Stores new work and tells the caller only afterwards. `prepare` seals it, and does so again
    /// when another tab changed the Account in between. It may also remove what the work replaces.
    pub(super) async fn accept_work<T>(
        &self,
        account_id: &AccountId,
        cancellation: &RequestCancellation,
        mut prepare: impl FnMut(
            &mut AccountState,
            &Session,
            &str,
        ) -> Result<(OperationRecord, T), RuntimeError>,
    ) -> Result<AcceptedWork<T>, RuntimeError> {
        self.ensure_open()?;
        let _storage = self.storage_of(account_id).await?;
        require_not_cancelled(cancellation, "caller cancelled before durable acceptance")?;
        let session = self.session(account_id)?;
        let now = super::create::rfc3339(self.clock.now_ms()?)?;
        let work = self.change_account(&session.scope, |state| {
            // Another change can hold the Replica writer while this one is cancelled.
            require_not_cancelled(cancellation, "caller cancelled before durable acceptance")?;
            let (operation, value) = prepare(state, &session, &now)?;
            let operation_id = operation.operation_id.clone();
            state.accept(operation)?;
            Ok(AcceptedWork {
                operation_id,
                replica_revision: state.revision + 1,
                value,
            })
        });
        let work = work.await?;
        self.wake_workers();
        require_not_cancelled(cancellation, "caller cancelled after durable acceptance")?;
        Ok(work)
    }
}

pub(super) fn require_not_cancelled(
    cancellation: &RequestCancellation,
    message: &'static str,
) -> Result<(), RuntimeError> {
    if cancellation.is_cancelled() {
        return Err(RuntimeError::new(RuntimeErrorCode::Cancelled, message));
    }
    Ok(())
}
