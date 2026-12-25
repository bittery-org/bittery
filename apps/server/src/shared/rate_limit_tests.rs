use std::time::Duration;

use super::*;
use crate::test_support::with_api_test_app;

const SHORT_WINDOW: Duration = Duration::from_secs(60);

/// It has just begun, so nearly all of it is left.
fn assert_nearly_whole(outcome: RateLimitOutcome, whole: Duration) {
    let left = outcome.again_in().expect("the limit is reached");
    assert!(
        left <= whole && left > whole.mul_f32(0.8),
        "{left:?} of {whole:?}"
    );
}

#[tokio::test]
async fn postgres_check_and_increment_allows_up_to_limit_then_blocks() {
    with_api_test_app("rate_limit_pg_counter", |app| async move {
        let limiter = PostgresRateLimiter::new(app.pool.clone());
        let scope = "test_counter";
        let key = "subject-a";

        for _ in 0..3 {
            assert_eq!(
                limiter
                    .check_and_increment(scope, key, 3, SHORT_WINDOW)
                    .await
                    .expect("counter should run"),
                RateLimitOutcome::Allowed
            );
        }
        assert_nearly_whole(
            limiter
                .check_and_increment(scope, key, 3, SHORT_WINDOW)
                .await
                .expect("counter should run"),
            SHORT_WINDOW,
        );

        // A different key is unaffected.
        assert_eq!(
            limiter
                .check_and_increment(scope, "subject-b", 3, SHORT_WINDOW)
                .await
                .expect("counter should run"),
            RateLimitOutcome::Allowed
        );
    })
    .await;
}

#[tokio::test]
async fn postgres_record_failure_locks_and_clear_resets() {
    with_api_test_app("rate_limit_pg_lockout", |app| async move {
        let limiter = PostgresRateLimiter::new(app.pool.clone());
        let scope = "test_lockout";
        let key = "account-a";
        let lock = Duration::from_secs(900);

        assert_eq!(
            limiter
                .is_locked(scope, key)
                .await
                .expect("lock check should run"),
            RateLimitOutcome::Allowed
        );

        assert_eq!(
            limiter
                .record_failure(scope, key, 3, lock)
                .await
                .expect("record failure should run"),
            RateLimitOutcome::Allowed
        );
        assert_eq!(
            limiter
                .record_failure(scope, key, 3, lock)
                .await
                .expect("record failure should run"),
            RateLimitOutcome::Allowed
        );
        assert_nearly_whole(
            limiter
                .record_failure(scope, key, 3, lock)
                .await
                .expect("record failure should run"),
            lock,
        );

        // Now locked.
        assert_nearly_whole(
            limiter
                .is_locked(scope, key)
                .await
                .expect("lock check should run"),
            lock,
        );

        limiter.clear(scope, key).await.expect("clear should run");

        assert_eq!(
            limiter
                .is_locked(scope, key)
                .await
                .expect("lock check should run"),
            RateLimitOutcome::Allowed
        );
        // Attempts reset after clear.
        assert_eq!(
            limiter
                .record_failure(scope, key, 3, lock)
                .await
                .expect("record failure should run"),
            RateLimitOutcome::Allowed
        );
    })
    .await;
}
