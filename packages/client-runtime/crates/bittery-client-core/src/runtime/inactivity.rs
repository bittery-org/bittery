//! Locking after a time without activity. Hosts report what the person does, and Core owns the time.
use super::*;
#[cfg(feature = "mobile")]
use std::collections::HashSet;

/// Whoever waits for a timer sleeps with the computer. So nothing stays open for longer than this after it.
const LOOK_MS: u64 = 1_000;
/// Another tab may have shared its activity or changed the timeout.
const READ_MS: u64 = 5_000;
const DEFAULT_TIMEOUT_MS: i64 = 10 * 60 * 1_000;
/// What somebody chooses instead of a time: locked as soon as they leave the app.
const ON_LEAVING: i64 = 0;
/// The shortest time there is to choose. It also counts for whoever locks on leaving and stays in the app.
const SHORTEST_TIMEOUT_MS: i64 = 5 * 60 * 1_000;

#[derive(Clone, PartialEq, Eq)]
struct Activity {
    account_id: AccountId,
    at: Moment,
}

/// Both go on while the computer sleeps. Somebody may set the clock back, and only the clock says the same
/// in every tab. So of the time that has passed since, whichever of them says more is right.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Moment {
    pub(super) clock_ms: u64,
    timer_ms: u64,
}

impl Moment {
    pub(super) fn until(self, now: Self) -> u64 {
        let by_clock = now.clock_ms.saturating_sub(self.clock_ms);
        by_clock.max(now.timer_ms.saturating_sub(self.timer_ms))
    }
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
        let at = self.moment()?;
        *self.inactivity.last() = Some(Activity {
            account_id: account_id.clone(),
            at,
        });
        if self.is_unlocked(account_id) {
            self.share_activity(at.clock_ms).await?;
        }
        self.inactivity.wake.notify_waiters();
        Ok(RuntimeResponse::ActivityRecorded)
    }

    pub(super) fn moment(&self) -> Result<Moment, RuntimeError> {
        Ok(Moment {
            clock_ms: self.clock.now_ms()?,
            timer_ms: self.device_timer.elapsed_ms(),
        })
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
        let at = Moment {
            clock_ms: self.now(),
            timer_ms: self.device_timer.elapsed_ms(),
        };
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
        *last = Some(Activity { account_id, at });
    }

    /// Not stored means that another tab may lock earlier, never later.
    pub(super) async fn share_unlock(&self) {
        let _ = self.share_activity(self.now()).await;
    }

    /// Locks everything when the time is over. Answers how long it lasts still, or `None` while it
    /// does not count.
    pub(super) async fn evaluate_inactivity(&self) -> Result<Option<u64>, RuntimeError> {
        self.ensure_open()?;
        if self.unlocked_by_own_clock().is_empty() {
            return Ok(None);
        }
        self.take_over_shared_activity().await;
        let Some(last) = self.inactivity.last().clone() else {
            return Ok(None);
        };
        let remaining = self.remaining_time(&last).await;
        if self.inactivity.last().as_ref() != Some(&last) {
            return Ok(Some(0));
        }
        match remaining {
            Ok(Some(0)) | Err(_) => {}
            Ok(remaining) => return Ok(remaining),
        }
        // A setting or a clock that cannot be read must never count as "never".
        let unlocked = self.unlocked_by_own_clock();
        self.lock_all(&unlocked.iter().collect::<Vec<_>>()).await?;
        remaining.map(|_| None)
    }

    fn unlocked_by_own_clock(&self) -> Vec<AccountId> {
        let mut unlocked = self.unlocked_accounts();
        unlocked.retain(|account_id| !self.counts_in_desktop_app(account_id));
        unlocked
    }

    /// The browser extension was used, so somebody is here. The Account that is open in the window stays
    /// the one whose time counts.
    pub async fn note_use_in_extension(&self) -> Result<(), RuntimeError> {
        self.evaluate_inactivity().await?;
        let at = self.moment()?;
        if self.unlocked_accounts().is_empty() {
            return Ok(());
        }
        if let Some(last) = &mut *self.inactivity.last() {
            last.at = at;
        }
        self.inactivity.wake.notify_waiters();
        Ok(())
    }

    /// Somebody has left the app of a phone, or `awaits_answer`: the app has opened a page of the system
    /// itself. Then the time goes on as if they were still in the app.
    #[cfg(feature = "mobile")]
    pub(super) async fn app_left(
        &self,
        awaits_answer: bool,
    ) -> Result<RuntimeResponse, RuntimeError> {
        if !awaits_answer {
            self.lock_on_leaving().await?;
        }
        let remaining = self.evaluate_inactivity().await?;
        Ok(RuntimeResponse::AppLeft {
            locks_in_ms: remaining.map(|left| u32::try_from(left).unwrap_or(u32::MAX)),
        })
    }

    /// The Account that somebody used last decides for all of them. One that is still opening also has a word of its
    /// own: it can be the first since the start of the app.
    #[cfg(feature = "mobile")]
    async fn lock_on_leaving(&self) -> Result<(), RuntimeError> {
        let account_ids: Vec<_> = self.access().accounts.keys().cloned().collect();
        let mut locked = HashSet::new();
        for account_id in &account_ids {
            // A setting that cannot be read must never count as "later".
            let chosen = self.chosen_timeout(account_id).await;
            if chosen.unwrap_or(ON_LEAVING) == ON_LEAVING {
                locked.insert(account_id.clone());
            }
        }
        let in_use = self.inactivity.last().clone().map(|last| last.account_id);
        let ended = {
            let mut access = self.access();
            if in_use.is_some_and(|in_use| locked.contains(&in_use)) {
                locked.extend(account_ids);
            } else {
                locked.retain(|account_id| access.session(account_id).is_none());
            }
            access.leave_app(&locked)
        };
        ended.gone().await;
        let mut unlocked = self.unlocked_by_own_clock();
        unlocked.retain(|account_id| locked.contains(account_id));
        // Whoever is signing in to another one goes on with that.
        let unlocked: Vec<_> = unlocked.iter().collect();
        self.lock_each(&unlocked, |_| Default::default()).await
    }

    async fn chosen_timeout(&self, account_id: &AccountId) -> Result<i64, RuntimeError> {
        let is_here = self.replica.snapshot(account_id).is_some();
        if is_here && !self.is_leaving(account_id) {
            let storage = &self.platform_storage;
            storage.load_inactivity_timeout(account_id).await
        } else {
            // The others stay protected after the selected Account has gone.
            Ok(DEFAULT_TIMEOUT_MS)
        }
    }

    async fn remaining_time(&self, last: &Activity) -> Result<Option<u64>, RuntimeError> {
        let timeout_ms = match self.chosen_timeout(&last.account_id).await? {
            ON_LEAVING => SHORTEST_TIMEOUT_MS,
            timeout_ms => timeout_ms,
        };
        let Ok(timeout_ms) = u64::try_from(timeout_ms) else {
            // Another tab may choose a time while this one waits for nothing.
            return Ok(self.shares_stored_data().then_some(READ_MS));
        };
        Ok(Some(
            timeout_ms.saturating_sub(last.at.until(self.moment()?)),
        ))
    }

    /// Another tab only writes what its clock showed. From here on the timer of this one counts too.
    /// What cannot be read is left out, so the time only ends earlier.
    async fn take_over_shared_activity(&self) {
        if !self.shares_stored_data() {
            return;
        }
        let shared = self.platform_storage.load_last_activity().await;
        let Ok(now) = self.moment() else {
            return;
        };
        // A time from the future was written by another clock setting and proves nothing.
        let shared = shared.ok().flatten().filter(|it| *it <= now.clock_ms);
        if let (Some(clock_ms), Some(last)) = (shared, &mut *self.inactivity.last()) {
            if clock_ms > last.at.clock_ms {
                last.at = Moment {
                    clock_ms,
                    timer_ms: now.timer_ms.saturating_sub(now.clock_ms - clock_ms),
                };
            }
        }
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
                    Some(remaining) => self.until_it_has_passed(remaining.min(READ_MS)).await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                () = wake => {}
                () = time_is_over => {}
            }
        }
    }

    async fn until_it_has_passed(&self, wait_ms: u64) {
        // A clock that does not work ends the wait as well.
        let Ok(begin) = self.moment() else {
            return;
        };
        loop {
            let passed_ms = self.moment().map_or(wait_ms, |now| begin.until(now));
            let left_ms = wait_ms.saturating_sub(passed_ms);
            if left_ms == 0 {
                return;
            }
            self.device_timer.sleep_ms(left_ms.min(LOOK_MS)).await;
        }
    }
}
