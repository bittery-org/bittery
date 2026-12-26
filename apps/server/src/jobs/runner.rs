use std::{future::Future, pin::Pin, sync::Arc};

use sqlx::PgPool;
use time::OffsetDateTime;
use tokio::{
    sync::watch,
    task::{JoinHandle, JoinSet},
    time::{sleep, timeout, Duration, Instant},
};
use tracing::{error, info};

use super::sql::{
    cleanup_expired_invitations, cleanup_expired_sessions, cleanup_former_members,
    cleanup_pending_attachment_uploads, cleanup_share_links, cleanup_tombstones,
    cleanup_verification_codes, prune_events, prune_rate_limit_state, prune_sync_events,
};
use crate::domains::stored_objects::delete_unused;
use crate::domains::vaults::{
    renew_old_favicons,
    rotation::{cleanup_rotation_plans, MAX_CLEANUP_BATCH},
};
use crate::integrations::{favicon::RemoteDocumentFetcher, storage::ObjectStorage};

type JobError = Box<dyn std::error::Error + Send + Sync>;
type JobFuture = Pin<Box<dyn Future<Output = Result<(), JobError>> + Send>>;
type JobFactory = Arc<dyn Fn() -> JobFuture + Send + Sync>;
#[derive(Clone)]
struct JobContext {
    pool: PgPool,
    storage: Arc<dyn ObjectStorage>,
    remote_documents: Arc<dyn RemoteDocumentFetcher>,
}
type JobFn = fn(JobContext) -> JobFuture;

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// Runs every `every` seconds, `offset` seconds after a multiple of `every` since the Unix epoch.
/// The epoch began on a Thursday at 00:00 UTC, so days start at midnight UTC and weeks on Thursday.
#[derive(Clone, Copy)]
struct Schedule {
    every: i64,
    offset: i64,
}

impl Schedule {
    /// The Unix second of the first run after `now`.
    fn next_run(self, now: i64) -> i64 {
        now - (now - self.offset).rem_euclid(self.every) + self.every
    }
}

const EVERY_15_MINUTES: Schedule = Schedule {
    every: 15 * MINUTE,
    offset: 0,
};
const EVERY_30_MINUTES: Schedule = Schedule {
    every: 30 * MINUTE,
    offset: 0,
};
const SUNDAY_AT_02_30: Schedule = Schedule {
    every: 7 * DAY,
    offset: 3 * DAY + 2 * HOUR + 30 * MINUTE,
};

const fn daily_at(hour: i64, minute: i64) -> Schedule {
    Schedule {
        every: DAY,
        offset: hour * HOUR + minute * MINUTE,
    }
}

/// Each job also runs once after the start, because a computer that is off every night would miss its time
/// again and again. One after the other, so that a small computer is not busy with all of them.
const FIRST_RUNS_APART: Duration = Duration::from_secs(20);

/// SECURITY.md says after how many days the server forgets an address and removes an Item from the Trash. So
/// those two do not wait for the next night.
const JOBS: [(&str, Schedule, JobFn); 12] = [
    (
        "expired-session-cleanup",
        EVERY_30_MINUTES,
        run_expired_session_cleanup,
    ),
    (
        "pending-attachment-upload-cleanup",
        EVERY_15_MINUTES,
        run_pending_attachment_cleanup,
    ),
    (
        "share-link-cleanup",
        EVERY_15_MINUTES,
        run_share_link_cleanup,
    ),
    (
        "unused-file-deletion",
        EVERY_15_MINUTES,
        run_unused_file_deletion,
    ),
    (
        "vault-key-rotation-plan-cleanup",
        EVERY_15_MINUTES,
        run_rotation_plan_cleanup,
    ),
    (
        "rate-limit-state-pruning",
        EVERY_30_MINUTES,
        run_rate_limit_state_pruning,
    ),
    ("tombstone-cleanup", EVERY_30_MINUTES, run_tombstone_cleanup),
    ("sync-event-pruning", daily_at(3, 0), run_sync_event_pruning),
    (
        "expired-invitation-cleanup",
        daily_at(3, 45),
        run_expired_invitation_cleanup,
    ),
    (
        "former-member-cleanup",
        daily_at(4, 0),
        run_former_member_cleanup,
    ),
    ("event-pruning", daily_at(4, 15), run_event_pruning),
    ("favicon-refresh", SUNDAY_AT_02_30, run_favicon_refresh),
];

pub struct JobRunner {
    shutdown_tx: watch::Sender<bool>,
    handles: Vec<JoinHandle<()>>,
}

impl JobRunner {
    pub fn start(
        pool: PgPool,
        storage: Arc<dyn ObjectStorage>,
        remote_documents: Arc<dyn RemoteDocumentFetcher>,
    ) -> Self {
        let context = JobContext {
            pool,
            storage,
            remote_documents,
        };
        let (shutdown_tx, _) = watch::channel(false);
        let handles = JOBS
            .into_iter()
            .zip(1..)
            .map(|((name, schedule, job), turn)| {
                let context = context.clone();
                spawn_scheduled_job(
                    name,
                    FIRST_RUNS_APART * turn,
                    schedule,
                    Arc::new(move || job(context.clone())),
                    shutdown_tx.subscribe(),
                )
            })
            .collect();

        Self {
            shutdown_tx,
            handles,
        }
    }

    #[cfg(test)]
    fn start_test_job(first_run_after: Duration, schedule: Schedule, job: JobFactory) -> Self {
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let handle = spawn_scheduled_job("test-job", first_run_after, schedule, job, shutdown_rx);
        Self {
            shutdown_tx,
            handles: vec![handle],
        }
    }

    #[cfg(test)]
    pub(crate) fn idle_for_test() -> Self {
        let (shutdown_tx, _) = watch::channel(false);
        Self {
            shutdown_tx,
            handles: Vec::new(),
        }
    }

    pub fn request_shutdown(&self) {
        self.shutdown_tx.send_replace(true);
    }

    #[cfg(test)]
    pub(crate) fn shutdown_receiver(&self) -> watch::Receiver<bool> {
        self.shutdown_tx.subscribe()
    }

    pub async fn shutdown(mut self, grace: Duration) -> bool {
        self.request_shutdown();
        let deadline = Instant::now() + grace;
        let mut finished_within_grace = true;

        for handle in &mut self.handles {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                finished_within_grace = false;
                break;
            };
            match timeout(remaining, handle).await {
                Ok(Ok(())) => {}
                Ok(Err(error)) => {
                    error!(error = %error, "scheduled job loop exited unexpectedly during shutdown");
                    finished_within_grace = false;
                }
                Err(_) => {
                    finished_within_grace = false;
                    break;
                }
            }
        }

        for handle in &self.handles {
            if !handle.is_finished() {
                handle.abort();
            }
        }
        for handle in &mut self.handles {
            if !handle.is_finished() {
                let _ = handle.await;
            }
        }
        finished_within_grace
    }
}

impl Drop for JobRunner {
    fn drop(&mut self) {
        for handle in &self.handles {
            handle.abort();
        }
    }
}

fn spawn_scheduled_job(
    job_name: &'static str,
    first_run_after: Duration,
    schedule: Schedule,
    job: JobFactory,
    mut shutdown: watch::Receiver<bool>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut wait = first_run_after;
        loop {
            if *shutdown.borrow() {
                return;
            }
            tokio::select! {
                _ = sleep(wait) => {}
                changed = shutdown.changed() => {
                    if changed.is_err() || *shutdown.borrow() {
                        return;
                    }
                }
            }

            if *shutdown.borrow() {
                return;
            }

            // Run each tick on its own task so a panic ends that tick instead
            // of this loop. Nothing ever awaits the loop's `JoinHandle`, so a
            // panic here would silently stop the job for the life of the
            // process. `rand` 0.10 turned `ThreadRng` reseed failure into a
            // panic (`could not reseed ThreadRng`) where 0.8 only warned, and
            // tombstone cleanup mints sync event IDs from `rand::rng()`.
            let mut run = JoinSet::new();
            run.spawn(job());
            match run.join_next().await {
                Some(Ok(Ok(()))) => {}
                Some(Ok(Err(error))) => {
                    error!(job = job_name, error = %error, "scheduled job failed");
                }
                Some(Err(join_error)) => {
                    error!(job = job_name, error = %join_error, "scheduled job panicked");
                }
                None => unreachable!("the scheduled run set contains one task"),
            }

            let now = OffsetDateTime::now_utc();
            let next_run = schedule.next_run(now.unix_timestamp());
            // The next run is at least the rest of the current second away.
            wait = Duration::from_secs(next_run.abs_diff(now.unix_timestamp()))
                - Duration::from_nanos(now.nanosecond().into());
        }
    })
}

fn run_expired_session_cleanup(context: JobContext) -> JobFuture {
    let pool = context.pool;
    Box::pin(async move {
        cleanup_expired_sessions(&pool).await?;
        cleanup_verification_codes(&pool).await?;
        Ok(())
    })
}

fn run_sync_event_pruning(context: JobContext) -> JobFuture {
    let pool = context.pool;
    Box::pin(async move {
        prune_sync_events(&pool).await?;
        Ok(())
    })
}

fn run_event_pruning(context: JobContext) -> JobFuture {
    let pool = context.pool;
    Box::pin(async move {
        prune_events(&pool).await?;
        Ok(())
    })
}

fn run_pending_attachment_cleanup(context: JobContext) -> JobFuture {
    Box::pin(async move {
        cleanup_pending_attachment_uploads(&context.pool).await?;
        Ok(())
    })
}

fn run_share_link_cleanup(context: JobContext) -> JobFuture {
    Box::pin(async move {
        cleanup_share_links(&context.pool).await?;
        Ok(())
    })
}

fn run_unused_file_deletion(context: JobContext) -> JobFuture {
    Box::pin(async move {
        delete_unused(&context.pool, context.storage.as_ref()).await?;
        Ok(())
    })
}

fn run_rate_limit_state_pruning(context: JobContext) -> JobFuture {
    let pool = context.pool;
    Box::pin(async move {
        prune_rate_limit_state(&pool).await?;
        Ok(())
    })
}

fn run_former_member_cleanup(context: JobContext) -> JobFuture {
    Box::pin(async move {
        cleanup_former_members(&context.pool).await?;
        Ok(())
    })
}

fn run_expired_invitation_cleanup(context: JobContext) -> JobFuture {
    Box::pin(async move {
        cleanup_expired_invitations(&context.pool).await?;
        Ok(())
    })
}

fn run_tombstone_cleanup(context: JobContext) -> JobFuture {
    let pool = context.pool;
    Box::pin(async move {
        cleanup_tombstones(&pool).await?;
        Ok(())
    })
}

fn run_rotation_plan_cleanup(context: JobContext) -> JobFuture {
    let pool = context.pool;
    Box::pin(async move {
        cleanup_rotation_plans(&pool, MAX_CLEANUP_BATCH).await?;
        Ok(())
    })
}

fn run_favicon_refresh(context: JobContext) -> JobFuture {
    Box::pin(async move {
        let fetcher = context.remote_documents.as_ref();
        let (processed, refreshed) = renew_old_favicons(&context.pool, fetcher).await?;
        if processed > 0 {
            info!(processed, refreshed, "favicon-refresh completed");
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use std::sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    };

    use tokio::{sync::Notify, time::Duration};

    use super::{
        daily_at, JobError, JobFuture, JobRunner, Schedule, DAY, EVERY_15_MINUTES,
        EVERY_30_MINUTES, SUNDAY_AT_02_30,
    };
    use time::{macros::datetime, OffsetDateTime};

    const EVERY_SECOND: Schedule = Schedule {
        every: 1,
        offset: 0,
    };

    #[test]
    fn each_schedule_names_its_next_run_in_utc() {
        // A Wednesday.
        let now = datetime!(2026-12-23 03:15:00 UTC);
        for (schedule, expected) in [
            (EVERY_15_MINUTES, datetime!(2026-12-23 03:30:00 UTC)),
            (EVERY_30_MINUTES, datetime!(2026-12-23 03:30:00 UTC)),
            (daily_at(3, 0), datetime!(2026-12-24 03:00:00 UTC)),
            (daily_at(3, 15), datetime!(2026-12-24 03:15:00 UTC)),
            (daily_at(3, 30), datetime!(2026-12-23 03:30:00 UTC)),
            (SUNDAY_AT_02_30, datetime!(2026-12-27 02:30:00 UTC)),
        ] {
            assert_eq!(
                schedule.next_run(now.unix_timestamp()),
                expected.unix_timestamp()
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_job_runs_soon_after_the_start_and_then_at_its_time() {
        let runs = Arc::new(AtomicUsize::new(0));
        let job = {
            let runs = Arc::clone(&runs);
            Arc::new(move || -> JobFuture {
                runs.fetch_add(1, Ordering::SeqCst);
                Box::pin(async { Ok(()) })
            })
        };
        // Its time was a minute ago, so the next one is almost a day away.
        let missed = Schedule {
            every: DAY,
            offset: OffsetDateTime::now_utc().unix_timestamp() - 60,
        };
        let _runner = JobRunner::start_test_job(Duration::from_secs(20), missed, job);

        tokio::time::sleep(Duration::from_secs(19)).await;
        assert_eq!(runs.load(Ordering::SeqCst), 0);
        tokio::time::sleep(Duration::from_secs(60)).await;
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        tokio::time::sleep(Duration::from_secs(24 * 60 * 60)).await;
        assert_eq!(runs.load(Ordering::SeqCst), 2);
    }

    struct CancellationProbe(Arc<AtomicBool>);

    impl Drop for CancellationProbe {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    #[tokio::test]
    async fn shutdown_stops_future_scheduled_runs() -> Result<(), JobError> {
        let run_count = Arc::new(AtomicUsize::new(0));
        let first_run = Arc::new(Notify::new());
        let job = {
            let run_count = Arc::clone(&run_count);
            let first_run = Arc::clone(&first_run);
            Arc::new(move || -> JobFuture {
                let run_count = Arc::clone(&run_count);
                let first_run = Arc::clone(&first_run);
                Box::pin(async move {
                    run_count.fetch_add(1, Ordering::SeqCst);
                    first_run.notify_one();
                    Ok(())
                })
            })
        };
        let runner = JobRunner::start_test_job(Duration::ZERO, EVERY_SECOND, job);

        tokio::time::timeout(Duration::from_secs(2), first_run.notified())
            .await
            .expect("the first scheduled run should start");
        let _ = runner.shutdown(Duration::from_secs(1)).await;
        let count_after_shutdown = run_count.load(Ordering::SeqCst);

        tokio::time::sleep(Duration::from_millis(1_100)).await;
        assert_eq!(run_count.load(Ordering::SeqCst), count_after_shutdown);
        Ok(())
    }

    #[tokio::test]
    async fn shutdown_allows_an_in_flight_run_to_finish() -> Result<(), JobError> {
        let started = Arc::new(Notify::new());
        let release = Arc::new(Notify::new());
        let completed = Arc::new(AtomicUsize::new(0));
        let job = {
            let started = Arc::clone(&started);
            let release = Arc::clone(&release);
            let completed = Arc::clone(&completed);
            Arc::new(move || -> JobFuture {
                let started = Arc::clone(&started);
                let release = Arc::clone(&release);
                let completed = Arc::clone(&completed);
                Box::pin(async move {
                    started.notify_one();
                    release.notified().await;
                    completed.fetch_add(1, Ordering::SeqCst);
                    Ok(())
                })
            })
        };
        let runner = JobRunner::start_test_job(Duration::ZERO, EVERY_SECOND, job);
        tokio::time::timeout(Duration::from_secs(2), started.notified())
            .await
            .expect("the scheduled run should start");

        let shutdown = tokio::spawn(runner.shutdown(Duration::from_secs(1)));
        tokio::time::sleep(Duration::from_millis(25)).await;
        assert!(!shutdown.is_finished(), "shutdown cancelled the active run");
        release.notify_one();

        let finished_within_grace = tokio::time::timeout(Duration::from_secs(1), shutdown)
            .await
            .expect("shutdown should finish after the active run")
            .expect("shutdown task should not panic");
        assert!(finished_within_grace);
        assert_eq!(completed.load(Ordering::SeqCst), 1);
        Ok(())
    }

    #[tokio::test]
    async fn shutdown_aborts_an_in_flight_run_after_the_grace_period() -> Result<(), JobError> {
        let started = Arc::new(Notify::new());
        let cancelled = Arc::new(AtomicBool::new(false));
        let job = {
            let started = Arc::clone(&started);
            let cancelled = Arc::clone(&cancelled);
            Arc::new(move || -> JobFuture {
                let started = Arc::clone(&started);
                let probe = CancellationProbe(Arc::clone(&cancelled));
                Box::pin(async move {
                    let _probe = probe;
                    started.notify_one();
                    std::future::pending::<()>().await;
                    Ok(())
                })
            })
        };
        let runner = JobRunner::start_test_job(Duration::ZERO, EVERY_SECOND, job);
        tokio::time::timeout(Duration::from_secs(2), started.notified())
            .await
            .expect("the scheduled run should start");

        let finished_within_grace = runner.shutdown(Duration::from_millis(20)).await;

        assert!(!finished_within_grace);
        assert!(
            cancelled.load(Ordering::SeqCst),
            "shutdown returned before the timed-out run was cancelled"
        );
        Ok(())
    }
}
