use std::sync::Arc;

use sqlx::{query, query_scalar};
use time::{Duration, OffsetDateTime};

use super::{
    cleanup_expired_sessions, cleanup_pending_attachment_uploads, cleanup_tombstones,
    cleanup_verification_codes, prune_events, prune_rate_limit_state, prune_sync_events,
};
use crate::domains::{stored_objects::delete_unused, vaults::rotation::cleanup_rotation_plans};
use crate::test_support::{
    overtaken_by, seed_item, seed_team, seed_user, seed_vault, with_api_test_app,
    RecordingObjectStorage,
};

#[tokio::test]
async fn events_go_after_a_year_and_the_id_of_a_deleted_user_stays_taken() {
    with_api_test_app("jobs_events", |app| async move {
        seed_user(&app.pool, "alice", "Alice", "alice@example.com").await;
        seed_vault(&app.pool, "vault", "Vault", "personal", "alice", None).await;
        seed_item(&app.pool, "item", "vault", "login", "data", "iv", "alice").await;
        query("INSERT INTO share_link (id, item_id, created_by_id, token_hash, access_mode, encrypted_item_data, encryption_iv, expires_at) VALUES ('link', 'item', 'alice', 'hash', 'anyone', 'data', 'iv', now())")
            .execute(&app.pool)
            .await
            .unwrap();
        for (id, action, days) in [
            ("old", "sign_in", 366),
            ("new", "sign_in", 364),
            ("deleted", "account_deleted", 4000),
        ] {
            query("INSERT INTO audit_log (id, user_id, user_name, team_id, action, created_at) VALUES ($1, 'alice', 'Alice', 'team', $2, now() - make_interval(days => $3))")
                .bind(id)
                .bind(action)
                .bind(days)
                .execute(&app.pool)
                .await
                .unwrap();
            query("INSERT INTO share_access_log (id, share_link_id, success, accessed_at) VALUES ($1, 'link', true, now() - make_interval(days => $2))")
                .bind(id)
                .bind(days)
                .execute(&app.pool)
                .await
                .unwrap();
        }

        for (id, days) in [("ended", 366), ("just ended", 364)] {
            query("INSERT INTO share_link (id, item_id, created_by_id, access_mode, allowed_email, status, expires_at, ended_at) VALUES ($1, 'item', 'alice', 'email-restricted', 'receiver@example.com', 'expired', now(), now() - make_interval(days => $2))")
                .bind(id)
                .bind(days)
                .execute(&app.pool)
                .await
                .unwrap();
        }

        assert_eq!(prune_events(&app.pool).await.unwrap(), 4);

        let left = query_scalar::<_, String>("SELECT id FROM audit_log UNION ALL SELECT 'link ' || id FROM share_access_log ORDER BY 1")
            .fetch_all(&app.pool)
            .await
            .unwrap();
        assert_eq!(left, ["deleted", "link new", "new"]);
        let named: Vec<String> = query_scalar("SELECT id FROM audit_log WHERE user_name IS NOT NULL OR team_id IS NOT NULL")
            .fetch_all(&app.pool)
            .await
            .unwrap();
        assert_eq!(named, ["new"]);
        let links = query_scalar::<_, String>("SELECT id FROM share_link ORDER BY id")
            .fetch_all(&app.pool)
            .await
            .unwrap();
        assert_eq!(links, ["just ended", "link"]);
    })
    .await;
}

#[tokio::test]
async fn time_based_pruning_deletes_only_expired_database_rows() {
    with_api_test_app("jobs_time_based_pruning", |app| async move {
        seed_user(
            &app.pool,
            "user_jobs_pruning",
            "Jobs Pruning",
            "jobs-pruning@example.com",
        )
        .await;
        let now = OffsetDateTime::now_utc();

        for (id, expires_at) in [
            ("session_jobs_expired", now - Duration::hours(1)),
            ("session_jobs_live", now + Duration::hours(1)),
        ] {
            query(
                "INSERT INTO session (id, token_hash, expires_at, user_id) VALUES ($1, $1, $2, $3)",
            )
            .bind(id)
            .bind(expires_at)
            .bind("user_jobs_pruning")
            .execute(&app.pool)
            .await
            .expect("session should seed");
        }

        for (id, created_at) in [
            ("sync_jobs_expired", now - Duration::days(32)),
            ("sync_jobs_last_expired", now - Duration::days(31)),
            ("sync_jobs_live", now - Duration::days(29)),
        ] {
            query(
                "INSERT INTO sync_event (id, event_type, entity_id, entity_type, user_id, created_at) VALUES ($1, 'vault_updated', $2, 'vault', $3, $4)",
            )
            .bind(id)
            .bind(id)
            .bind("user_jobs_pruning")
            .bind(created_at)
            .execute(&app.pool)
            .await
            .expect("sync event should seed");
        }

        for (key, updated_at, locked_until) in [
            ("expired", now - Duration::days(3), None),
            ("recent", now - Duration::days(1), None),
            (
                "still-locked",
                now - Duration::days(3),
                Some(now + Duration::hours(1)),
            ),
        ] {
            query(
                "INSERT INTO rate_limit_state (scope, key, updated_at, locked_until) VALUES ('jobs', $1, $2, $3)",
            )
            .bind(key)
            .bind(updated_at)
            .bind(locked_until)
            .execute(&app.pool)
            .await
            .expect("rate-limit row should seed");
        }

        assert_eq!(cleanup_expired_sessions(&app.pool).await.unwrap(), 1);
        assert_eq!(prune_sync_events(&app.pool).await.unwrap(), 1);
        assert_eq!(prune_rate_limit_state(&app.pool).await.unwrap(), 1);

        let sessions = query_scalar::<_, String>("SELECT id FROM session ORDER BY id")
            .fetch_all(&app.pool)
            .await
            .unwrap();
        assert_eq!(sessions, ["session_jobs_live"]);
        let events = query_scalar::<_, String>("SELECT id FROM sync_event ORDER BY id")
            .fetch_all(&app.pool)
            .await
            .unwrap();
        assert_eq!(events, ["sync_jobs_last_expired", "sync_jobs_live"]);
        let limiter_keys = query_scalar::<_, String>(
            "SELECT key FROM rate_limit_state WHERE scope = 'jobs' ORDER BY key",
        )
        .fetch_all(&app.pool)
        .await
        .unwrap();
        assert_eq!(limiter_keys, ["recent", "still-locked"]);
    })
    .await;
}

#[tokio::test]
async fn pending_attachment_cleanup_deletes_expired_reservations_and_storage_objects() {
    with_api_test_app("jobs_pending_attachment_cleanup", |app| async move {
        seed_user(
            &app.pool,
            "user_jobs_attachment",
            "Jobs Attachment",
            "jobs-attachment@example.com",
        )
        .await;
        seed_team(
            &app.pool,
            "team_jobs_attachment",
            "Jobs Attachment Team",
            "user_jobs_attachment",
            "organization",
        )
        .await;
        seed_vault(
            &app.pool,
            "vault_jobs_attachment",
            "Jobs Attachment Vault",
            "team",
            "user_jobs_attachment",
            Some("team_jobs_attachment"),
        )
        .await;
        seed_item(
            &app.pool,
            "item_jobs_attachment",
            "vault_jobs_attachment",
            "login",
            "encrypted",
            "iv",
            "user_jobs_attachment",
        )
        .await;
        let now = OffsetDateTime::now_utc();
        for (id, key, expires_at, consumed_at) in [
            (
                "upload_jobs_expired",
                "attachments/jobs/expired",
                now - Duration::hours(1),
                None,
            ),
            (
                "upload_jobs_live",
                "attachments/jobs/live",
                now + Duration::hours(1),
                None,
            ),
            (
                "upload_jobs_consumed",
                "attachments/jobs/consumed",
                now - Duration::hours(1),
                Some(now - Duration::minutes(30)),
            ),
        ] {
            query(
                "INSERT INTO pending_attachment_upload (id, vault_id, item_id, storage_key, file_size, storage_size, created_by, expires_at, consumed_at, attachment_id) VALUES ($1, $2, $3, $4, 1, 1, $5, $6, $7, $8)",
            )
            .bind(id)
            .bind("vault_jobs_attachment")
            .bind("item_jobs_attachment")
            .bind(key)
            .bind("user_jobs_attachment")
            .bind(expires_at)
            .bind(consumed_at)
            .bind(format!("attachment_{id}"))
            .execute(&app.pool)
            .await
            .expect("pending upload should seed");
        }

        let storage = Arc::new(RecordingObjectStorage::succeeding(None));
        assert_eq!(
            cleanup_pending_attachment_uploads(&app.pool).await.unwrap(),
            1
        );
        delete_unused(&app.pool, storage.as_ref()).await.unwrap();
        assert_eq!(
            storage.calls(),
            ["delete:attachments/jobs/expired".to_string()]
        );
        let remaining = query_scalar::<_, String>(
            "SELECT id FROM pending_attachment_upload ORDER BY id",
        )
        .fetch_all(&app.pool)
        .await
        .unwrap();
        assert_eq!(remaining, ["upload_jobs_consumed", "upload_jobs_live"]);
    })
    .await;
}

#[tokio::test]
async fn tombstone_cleanup_deletes_only_old_items_and_emits_sync_events() {
    with_api_test_app("jobs_tombstone_cleanup", |app| async move {
        seed_user(
            &app.pool,
            "user_jobs_tombstone",
            "Jobs Tombstone",
            "jobs-tombstone@example.com",
        )
        .await;
        seed_vault(
            &app.pool,
            "vault_jobs_tombstone",
            "Jobs Tombstone Vault",
            "personal",
            "user_jobs_tombstone",
            None,
        )
        .await;
        for id in ["item_jobs_old_tombstone", "item_jobs_recent_tombstone"] {
            seed_item(
                &app.pool,
                id,
                "vault_jobs_tombstone",
                "login",
                "encrypted",
                "iv",
                "user_jobs_tombstone",
            )
            .await;
        }
        let now = OffsetDateTime::now_utc();
        query("UPDATE item SET deleted_at = $1 WHERE id = $2")
            .bind(now - Duration::days(91))
            .bind("item_jobs_old_tombstone")
            .execute(&app.pool)
            .await
            .unwrap();
        query("UPDATE item SET deleted_at = $1 WHERE id = $2")
            .bind(now - Duration::days(89))
            .bind("item_jobs_recent_tombstone")
            .execute(&app.pool)
            .await
            .unwrap();

        assert_eq!(cleanup_tombstones(&app.pool).await.unwrap(), 1);

        let remaining = query_scalar::<_, String>("SELECT id FROM item ORDER BY id")
            .fetch_all(&app.pool)
            .await
            .unwrap();
        assert_eq!(remaining, ["item_jobs_recent_tombstone"]);
        let events: i64 = query_scalar(
            "SELECT count(*) FROM sync_event WHERE entity_id = $1 AND event_type = 'item_permanently_deleted'",
        )
        .bind("item_jobs_old_tombstone")
        .fetch_one(&app.pool)
        .await
        .unwrap();
        assert_eq!(events, 1);
    })
    .await;
}

#[tokio::test]
async fn an_item_restored_while_the_tombstone_cleanup_waits_survives() {
    with_api_test_app("jobs_tombstone_restore", |app| async move {
        seed_user(&app.pool, "user", "User", "restore@example.com").await;
        seed_vault(&app.pool, "vault", "Vault", "personal", "user", None).await;
        seed_item(&app.pool, "item", "vault", "login", "data", "iv", "user").await;
        query("UPDATE item SET deleted_at = now() - INTERVAL '91 days'")
            .execute(&app.pool)
            .await
            .unwrap();

        let deleted = overtaken_by(
            &app.pool,
            "UPDATE item SET deleted_at = NULL, version = version + 1",
            cleanup_tombstones(&app.pool),
        )
        .await;

        assert_eq!(deleted.unwrap(), 0);
        let events: i64 = query_scalar("SELECT COUNT(*) FROM sync_event")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(events, 0);
    })
    .await;
}

#[tokio::test]
async fn rotation_plan_cleanup_deletes_expired_plans_and_cascades_staged_data() {
    with_api_test_app("jobs_rotation_plan_cleanup", |app| async move {
        seed_user(
            &app.pool,
            "user_jobs_rotation",
            "Jobs Rotation",
            "jobs-rotation@example.com",
        )
        .await;
        seed_vault(
            &app.pool,
            "vault_jobs_rotation",
            "Jobs Rotation Vault",
            "personal",
            "user_jobs_rotation",
            None,
        )
        .await;
        let now = OffsetDateTime::now_utc();
        let (past, future) = (now - Duration::hours(1), now + Duration::hours(1));
        for (id, idle_expires_at, absolute_expires_at, completed_at) in [
            ("rotation_plan_jobs_completed", past, future, Some(past)),
            ("rotation_plan_jobs_expired", past, past, Some(past)),
            ("rotation_plan_jobs_idle", past, future, None),
            ("rotation_plan_jobs_live", future, future, None),
        ] {
            query(
                "INSERT INTO vault_key_rotation_plan (id, vault_id, initiator_user_id, expected_key_version, idle_expires_at, absolute_expires_at, completed_at) VALUES ($1, $2, $3, 1, $4, $5, $6)",
            )
            .bind(id)
            .bind("vault_jobs_rotation")
            .bind("user_jobs_rotation")
            .bind(idle_expires_at)
            .bind(absolute_expires_at)
            .bind(completed_at)
            .execute(&app.pool)
            .await
            .expect("rotation plan should seed");
        }
        query(
            "INSERT INTO vault_key_rotation_plan_record (plan_id, kind, entity_id, expected_version, input, output) VALUES ($1, 'item', 'item_jobs_rotation', 1, '{}', '{}')",
        )
        .bind("rotation_plan_jobs_expired")
        .execute(&app.pool)
        .await
        .expect("rotation record should seed");

        assert_eq!(cleanup_rotation_plans(&app.pool, 10).await.unwrap(), 2);

        let plans = query_scalar::<_, String>(
            "SELECT id FROM vault_key_rotation_plan ORDER BY id",
        )
        .fetch_all(&app.pool)
        .await
        .unwrap();
        assert_eq!(
            plans,
            ["rotation_plan_jobs_completed", "rotation_plan_jobs_live"]
        );
        let child_rows: i64 = query_scalar(
            "SELECT COUNT(*) FROM vault_key_rotation_plan_record",
        )
        .fetch_one(&app.pool)
        .await
        .unwrap();
        assert_eq!(child_rows, 0);
    })
    .await;
}

#[tokio::test]
async fn codes_go_when_nobody_can_use_them_and_nothing_counts_them() {
    with_api_test_app("jobs_verification_codes", |app| async move {
        seed_user(&app.pool, "alice", "Alice", "alice@example.com").await;
        seed_vault(&app.pool, "vault", "Vault", "personal", "alice", None).await;
        seed_item(&app.pool, "item", "vault", "login", "data", "iv", "alice").await;
        for statement in [
            "INSERT INTO share_link (id, item_id, created_by_id, token_hash, status, encrypted_item_data, encryption_iv, expires_at, ended_at) SELECT id, 'item', 'alice', id, status::share_link_status, content, content, now() + interval '1 day', CASE WHEN content IS NULL THEN now() END FROM (VALUES ('open', 'active', 'x'), ('ended', 'revoked', NULL)) AS link (id, status, content)",
            "INSERT INTO verification_code (id, purpose, share_link_id, user_id, email, code_hash, expires_at, used_at) SELECT id, purpose, link, person, 'a@example.com', id, now() + age::interval, CASE WHEN used THEN now() END FROM (VALUES
                ('recovery_old', 'recovery', NULL, NULL, '-1 minute', true),
                ('recovery_used', 'recovery', NULL, NULL, '1 minute', true),
                ('change_old', 'email_change', NULL, 'alice', '-1 minute', false),
                ('change_new', 'email_change', NULL, 'alice', '1 minute', false),
                ('share_open', 'share_email', 'open', NULL, '-1 minute', true),
                ('share_ended', 'share_email', 'ended', NULL, '-1 minute', true)
             ) AS code (id, purpose, link, person, age, used)",
        ] {
            query(statement).execute(&app.pool).await.unwrap();
        }

        assert_eq!(cleanup_verification_codes(&app.pool).await.unwrap(), 3);

        let left: Vec<String> = query_scalar("SELECT id FROM verification_code ORDER BY id")
            .fetch_all(&app.pool)
            .await
            .unwrap();
        assert_eq!(left, ["change_new", "recovery_used", "share_open"]);
    })
    .await;
}
