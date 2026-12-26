use super::*;
use crate::test_support::{seed_user, with_api_test_app};
use sqlx::postgres::PgPoolOptions;

#[test]
fn session_platform_helpers_normalize_inputs_and_web_client_ids() {
    assert_eq!(normalize_session_platform(None), "desktop");
    assert_eq!(normalize_session_platform(Some(" web ")), "web");
    assert_eq!(normalize_session_platform(Some(" iOS ")), "mobile");
    assert_eq!(normalize_session_platform(Some("unknown")), "desktop");

    assert_eq!(session_duration_for_platform("web"), Duration::hours(24));
    assert_eq!(
        session_duration_for_platform("extension"),
        Duration::days(7)
    );
    assert_eq!(session_duration_for_platform("desktop"), Duration::days(30));

    assert_eq!(
        normalized_session_client_id(Some(" browser-1 ".to_string())).as_deref(),
        Some("browser-1"),
    );
    assert_eq!(normalized_session_client_id(Some("   ".to_string())), None);
}

#[test]
fn an_app_is_named_after_its_system() {
    for (platform, user_agent, name) in [
        (
            "mobile",
            "Bittery/1.0.0 (Android 16)",
            "Bittery on Android 16",
        ),
        (
            "mobile",
            "Bittery/1.0.0 (iPhone OS 26.1)",
            "Bittery on iOS 26.1",
        ),
        (
            "desktop",
            "Bittery/1.0.0 (macOS)",
            "Bittery Desktop on macOS",
        ),
    ] {
        let device = parse_user_agent(user_agent, Some(platform));
        assert_eq!(device.device_name, name);
        assert_eq!(device.browser_name, None);
    }
}

#[test]
fn device_helpers_prefer_explicit_platform_and_build_expected_labels() {
    assert_eq!(
        detect_platform("mozilla/5.0 (iphone)", Some("extension")),
        "extension"
    );
    assert_eq!(detect_platform("mozilla/5.0 (iphone)", None), "ios");
    assert_eq!(detect_platform("mozilla/5.0 (android)", None), "android");
    assert_eq!(detect_platform("mozilla/5.0 (macintosh)", None), "web");

    assert_eq!(
        build_device_name("extension", Some("macOS"), None, Some("Safari")),
        "Bittery Extension (Safari on macOS)",
    );
    assert_eq!(
        build_device_name("ios", Some("iOS"), Some("17.5"), None),
        "Bittery on iOS 17.5",
    );
    assert_eq!(
        build_device_name("web", Some("Windows"), None, Some("Chrome")),
        "Chrome on Windows",
    );
    assert_eq!(build_device_name("web", None, None, None), "Unknown Device");
}

#[tokio::test]
async fn postgres_verification_propagates_backend_failures() {
    let pool = PgPoolOptions::new()
        .connect_lazy("postgres://test:test@127.0.0.1:1/bittery_session_failure")
        .expect("fixed unavailable database URL should parse");
    let sessions = SessionService::from_pool(pool.clone());
    pool.close().await;

    let error = sessions
        .verify_token("token")
        .await
        .expect_err("an unavailable session store must not look like a missing session");

    assert_eq!(
        error.code,
        crate::shared::error_code::ErrorCode::InternalError
    );
    assert_eq!(error.message, "Session store is unavailable");
}

async fn with_sessions<F, Fut>(name: &str, test: F)
where
    F: FnOnce(PgPool, SessionService) -> Fut,
    Fut: std::future::Future<Output = ()>,
{
    with_api_test_app(name, |app| async move {
        for user in ["alice", "bob"] {
            seed_user(&app.pool, user, user, &format!("{user}@example.com")).await;
        }
        test(app.pool.clone(), app.state.sessions.clone()).await;
    })
    .await;
}

async fn is_live(sessions: &SessionService, token: &str) -> bool {
    sessions.verify_token(token).await.unwrap().is_some()
}

#[tokio::test]
async fn a_renewal_keeps_the_device_and_an_expired_session_has_none() {
    with_sessions("session_renewal", |pool, sessions| async move {
        let current = sessions
            .issue_session_for_tests("alice", "extension", Some("extension-1"))
            .await;
        let next = sessions.refresh_session(&current).await.unwrap();
        let renewed = sessions.verify_token(&next.token).await.unwrap().unwrap();
        assert_eq!(renewed.platform, "extension");
        assert_eq!(renewed.client_id.as_deref(), Some("extension-1"));
        let days = (renewed.expires_at - OffsetDateTime::now_utc()).whole_days();
        assert_eq!(days, 6, "seven days, less the moment since");

        query("UPDATE session SET expires_at = NOW() - INTERVAL '1 minute'")
            .execute(&pool)
            .await
            .unwrap();
        let error = sessions.refresh_session(&renewed).await.unwrap_err();
        assert_eq!(error.message, "Session expired");
        assert!(!is_live(&sessions, &next.token).await);
    })
    .await;
}

#[tokio::test]
async fn an_app_that_signs_in_again_replaces_its_session() {
    with_sessions("session_same_app", |_, sessions| async move {
        let sign_in = || sessions.issue_session_for_tests("alice", "desktop", Some("desktop-1"));
        let first = sign_in().await;
        let second = sign_in().await;
        assert!(!is_live(&sessions, &first.token).await);
        assert!(is_live(&sessions, &second.token).await);
    })
    .await;
}

#[tokio::test]
async fn a_browser_is_one_device_with_all_its_tabs() {
    with_sessions("session_browser", |pool, sessions| async move {
        let mut tabs = Vec::new();
        for (tab, days_ago) in [("1", 1), ("2", 2)] {
            let request = RequestMetadata {
                client_id: Some("browser-1".to_string()),
                client_tab: Some(tab.to_string()),
                app_platform: Some("web".to_string()),
                ..RequestMetadata::default()
            };
            let session = sessions
                .create_session("alice", "verifier", &request, None)
                .await
                .unwrap();
            query("UPDATE session SET last_active_at = NOW() - make_interval(days => $1) WHERE id = $2")
                .bind(days_ago)
                .bind(&session.session_id)
                .execute(&pool)
                .await
                .unwrap();
            tabs.push(session);
        }
        let app = sessions.issue_session_for_tests("alice", "desktop", None).await;
        let other = sessions
            .issue_session_for_tests("bob", "web", Some("browser-1"))
            .await;

        // The browser stands there with the tab that was used last.
        let devices = sessions.list_devices("alice", &app.session_id).await.unwrap();
        let ids: Vec<_> = devices.iter().map(|device| device.id.as_str()).collect();
        assert_eq!(ids, [app.session_id.as_str(), tabs[0].session_id.as_str()]);
        assert!(devices[0].is_current_session && !devices[1].is_current_session);

        sessions
            .rename_device(&tabs[1].session_id, "alice", "Kitchen")
            .await
            .unwrap();
        let named: Vec<String> =
            query_scalar("SELECT id FROM session WHERE device_name = 'Kitchen' ORDER BY last_active_at DESC")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(named, [tabs[0].session_id.as_str(), tabs[1].session_id.as_str()]);

        // Nobody signs out a device of somebody else.
        let foreign = sessions.revoke_device(&other.session_id, "alice").await.unwrap();
        assert!(foreign.is_empty());
        let ended = sessions.revoke_device(&tabs[1].session_id, "alice").await.unwrap();
        assert_eq!(ended.len(), 2);
        for tab in &tabs {
            assert!(!is_live(&sessions, &tab.token).await);
        }
        assert!(is_live(&sessions, &app.token).await);
        assert!(is_live(&sessions, &other.token).await);
    })
    .await;
}

#[tokio::test]
async fn every_tab_of_a_browser_has_its_own_session() {
    with_sessions("session_tabs", |_, sessions| async move {
        let user_id = "alice";
        let tab = |number: &str| RequestMetadata {
            client_id: Some("browser-1".to_string()),
            client_tab: Some(number.to_string()),
            app_platform: Some("web".to_string()),
            ..RequestMetadata::default()
        };
        let verify = |token: String| {
            let sessions = sessions.clone();
            async move { sessions.verify_token(&token).await.unwrap() }
        };
        let sign_in = |number: &'static str| {
            let sessions = sessions.clone();
            let request = tab(number);
            async move {
                sessions
                    .create_session(user_id, "verifier", &request, None)
                    .await
                    .unwrap()
            }
        };
        let first = sign_in("1").await;
        sessions
            .rename_device(&first.session_id, user_id, "Work laptop")
            .await
            .unwrap();
        let second = sign_in("2").await;
        let first_session = verify(first.token.clone())
            .await
            .expect("the first tab stays signed in");

        // Unlocking the same tab again leaves nothing behind.
        let second_again = sign_in("2").await;
        assert!(verify(second.token).await.is_none());

        let renewed = sessions.refresh_session(&first_session).await.unwrap();
        assert!(verify(second_again.token.clone()).await.is_some());

        let devices = sessions
            .list_devices(user_id, &second_again.session_id)
            .await
            .unwrap();
        assert_eq!(devices.len(), 1, "one browser is one device");
        assert!(devices[0].is_current_session);
        assert_eq!(devices[0].device_name.as_deref(), Some("Work laptop"));

        let revoked = sessions
            .revoke_device(&renewed.session_id, user_id)
            .await
            .unwrap();
        assert_eq!(revoked.len(), 2);
        assert!(verify(renewed.token).await.is_none());
        assert!(verify(second_again.token).await.is_none());
    })
    .await;
}

#[tokio::test]
async fn whoever_missed_the_reply_to_a_renewal_asks_again_with_the_same_token() {
    with_api_test_app("session_renewal_reply", |app| async move {
        seed_user(&app.pool, "user-1", "One", "one@example.com").await;
        let sessions = app.state.sessions.clone();
        let old = sessions
            .issue_session_for_tests("user-1", "web", Some("client-1"))
            .await;
        let lost = sessions.refresh_session(&old).await.unwrap();

        let still = sessions.verify_token(&old.token).await.unwrap();
        let still = still.expect("a request that was on its way still counts");
        assert_eq!(still.session_id, lost.session_id);
        let renewed = sessions.refresh_session(&still).await.unwrap();

        assert!(sessions.verify_token(&lost.token).await.unwrap().is_none());
        assert!(sessions
            .verify_token(&renewed.token)
            .await
            .unwrap()
            .is_some());
        let rows: i64 = query_scalar("SELECT COUNT(*) FROM session WHERE user_id = 'user-1'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(rows, 1, "a renewal never adds a Session");

        query("UPDATE session SET replaced_id_expires_at = NOW()")
            .execute(&app.pool)
            .await
            .unwrap();
        assert!(sessions.verify_token(&old.token).await.unwrap().is_none());

        // Signing out ends both.
        let last = sessions
            .verify_token(&renewed.token)
            .await
            .unwrap()
            .unwrap();
        let newest = sessions.refresh_session(&last).await.unwrap();
        sessions.delete_session(&newest.session_id).await.unwrap();
        for token in [&last.token, &newest.token] {
            assert!(sessions.verify_token(token).await.unwrap().is_none());
        }
    })
    .await;
}

/// The minute of a replaced token starts once. Whoever has only that token cannot go on with it.
#[tokio::test]
async fn a_replaced_token_does_not_extend_its_own_minute() {
    with_api_test_app("session_renewal_minute", |app| async move {
        seed_user(&app.pool, "user-1", "One", "one@example.com").await;
        let sessions = app.state.sessions.clone();
        let old = sessions
            .issue_session_for_tests("user-1", "web", Some("client-1"))
            .await;
        sessions.refresh_session(&old).await.unwrap();
        query("UPDATE session SET replaced_id_expires_at = NOW() + INTERVAL '10 seconds'")
            .execute(&app.pool)
            .await
            .unwrap();
        let end = || async {
            query_scalar::<_, OffsetDateTime>("SELECT replaced_id_expires_at FROM session")
                .fetch_one(&app.pool)
                .await
                .unwrap()
        };
        let first_end = end().await;

        let still = sessions.verify_token(&old.token).await.unwrap().unwrap();
        let renewed = sessions.refresh_session(&still).await.unwrap();
        assert_eq!(end().await, first_end);

        // The next token gets a minute of its own.
        let current = sessions.verify_token(&renewed.token).await.unwrap();
        sessions.refresh_session(&current.unwrap()).await.unwrap();
        assert!(end().await > first_end);
        assert!(sessions.verify_token(&old.token).await.unwrap().is_none());
    })
    .await;
}
