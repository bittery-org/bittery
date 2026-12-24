//! Locking after a time without activity. Hosts report what the person does, and Core owns the time.
use super::*;

/// No timer counts the time a computer slept. So nothing stays open for longer than this after it.
const LOOK_MS: u64 = 1_000;
/// Another tab may have shared its activity or changed the timeout.
const READ_MS: u64 = 5_000;
const DEFAULT_TIMEOUT_MS: i64 = 10 * 60 * 1_000;

#[derive(Clone, PartialEq, Eq)]
struct Activity {
    account_id: AccountId,
    at_ms: u64,
}

#[derive(Default)]
pub(super) struct InactivityState {
    last: Mutex<Option<Activity>>,
    pub(super) wake: tokio::sync::Notify,
}

impl InactivityState {
    fn last(&self) -> std::sync::MutexGuard<'_, Option<Activity>> {
        self.last.lock().expect("activity lock poisoned")
    }
}

impl Runtime {
    pub(super) async fn request_local_security(
        &self,
        request: RuntimeRequest,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let account_id = request
            .account_id()
            .expect("local security command is Account scoped")
            .clone();
        self.ensure_open()?;
        self.require_snapshot(&account_id)?;
        if matches!(&request, RuntimeRequest::RecordActivity { .. }) {
            return self.record_activity(&account_id).await;
        }
        let _storage = self.storage_of(&account_id).await?;
        if let RuntimeRequest::SetInactivityTimeout { timeout_ms, .. } = request {
            self.platform_storage
                .store_inactivity_timeout(&account_id, timeout_ms)
                .await?;
            self.inactivity.wake.notify_waiters();
        }
        self.local_security_settings(account_id).await
    }

    async fn record_activity(
        &self,
        account_id: &AccountId,
    ) -> Result<RuntimeResponse, RuntimeError> {
        // Input after the time was over must not extend it, for example after the computer slept.
        self.evaluate_inactivity().await?;
        let at_ms = self.clock.now_ms()?;
        *self.inactivity.last() = Some(Activity {
            account_id: account_id.clone(),
            at_ms,
        });
        if self.is_unlocked(account_id) {
            self.share_activity(at_ms).await?;
        }
        self.inactivity.wake.notify_waiters();
        Ok(RuntimeResponse::ActivityRecorded)
    }

    async fn local_security_settings(
        &self,
        account_id: AccountId,
    ) -> Result<RuntimeResponse, RuntimeError> {
        Ok(RuntimeResponse::LocalSecuritySettings {
            inactivity_timeout_ms: self
                .platform_storage
                .load_inactivity_timeout(&account_id)
                .await?,
            master_password_reentry_period_ms: self
                .platform_storage
                .load_local_security()
                .await?
                .map_or(super::biometric::DEFAULT_REENTRY_MS, |value| {
                    value.master_password_reentry_period_ms
                }),
            account_id,
        })
    }

    /// Activity in one tab counts for every tab.
    async fn share_activity(&self, at_ms: u64) -> Result<(), RuntimeError> {
        if !self.shares_stored_data() {
            return Ok(());
        }
        self.platform_storage.store_last_activity(at_ms).await
    }

    /// Whoever unlocks is there. This comes before the Account is open, or its old activity would lock
    /// it at once.
    pub(super) fn note_unlock(&self, account_id: &AccountId) {
        // Without a clock nothing proves activity, so the Account locks.
        let at_ms = self.now();
        let mut last = self.inactivity.last();
        let is_selected = last.as_ref().is_none_or(|last| {
            last.account_id == *account_id || self.replica.snapshot(&last.account_id).is_none()
        });
        let account_id = if is_selected {
            account_id.clone()
        } else {
            let selected = last.as_ref().map(|last| last.account_id.clone());
            selected.unwrap_or_else(|| account_id.clone())
        };
        *last = Some(Activity { account_id, at_ms });
    }

    /// Not stored means that another tab may lock earlier, never later.
    pub(super) async fn share_unlock(&self) {
        let _ = self.share_activity(self.now()).await;
    }

    /// Locks everything when the time is over. Answers how long it lasts still, or `None` while it
    /// does not count.
    pub(super) async fn evaluate_inactivity(&self) -> Result<Option<u64>, RuntimeError> {
        self.ensure_open()?;
        let Some(last) = self.inactivity.last().clone() else {
            return Ok(None);
        };
        if self.unlocked_accounts().is_empty() {
            return Ok(None);
        }
        let remaining = self.remaining_time(&last).await;
        if self.inactivity.last().as_ref() != Some(&last) {
            return Ok(Some(0));
        }
        match remaining {
            Ok(Some(0)) | Err(_) => {}
            Ok(remaining) => return Ok(remaining),
        }
        // A setting or a clock that cannot be read must never count as "never".
        let unlocked = self.unlocked_accounts();
        self.lock_all(&unlocked.iter().collect::<Vec<_>>()).await?;
        remaining.map(|_| None)
    }

    async fn remaining_time(&self, last: &Activity) -> Result<Option<u64>, RuntimeError> {
        let is_here = self.replica.snapshot(&last.account_id).is_some();
        let timeout_ms = if is_here && !self.is_leaving(&last.account_id) {
            let storage = &self.platform_storage;
            storage.load_inactivity_timeout(&last.account_id).await?
        } else {
            // The others stay protected after the selected Account has gone.
            DEFAULT_TIMEOUT_MS
        };
        let Ok(timeout_ms) = u64::try_from(timeout_ms) else {
            // Another tab may choose a time while this one waits for nothing.
            return Ok(self.shares_stored_data().then_some(READ_MS));
        };
        let now_ms = self.clock.now_ms()?;
        let shared = if self.shares_stored_data() {
            // A time from the future was written by another clock setting and proves nothing.
            let shared = self.platform_storage.load_last_activity().await;
            shared.ok().flatten().filter(|shared| *shared <= now_ms)
        } else {
            None
        };
        let last_ms = last.at_ms.max(shared.unwrap_or(0));
        let elapsed_ms = now_ms.saturating_sub(last_ms);
        Ok(Some(timeout_ms.saturating_sub(elapsed_ms)))
    }

    pub(super) async fn run_inactivity(&self) {
        loop {
            let mut wake = std::pin::pin!(self.inactivity.wake.notified());
            wake.as_mut().enable();
            if self.is_closed() {
                return;
            }
            let remaining = self.evaluate_inactivity().await.ok().flatten();
            let time_is_over = async {
                match remaining {
                    Some(remaining) => self.until_the_clock_says(remaining.min(READ_MS)).await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                () = wake => {}
                () = time_is_over => {}
            }
        }
    }

    async fn until_the_clock_says(&self, wait_ms: u64) {
        let until_ms = self.now().saturating_add(wait_ms);
        loop {
            // A clock that stops working ends the wait as well.
            let left_ms = until_ms.saturating_sub(self.clock.now_ms().unwrap_or(until_ms));
            if left_ms == 0 {
                return;
            }
            self.device_timer.sleep_ms(left_ms.min(LOOK_MS)).await;
        }
    }
}
