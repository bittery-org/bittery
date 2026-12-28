use std::net::SocketAddr;

use axum::{
    body::{to_bytes, Body},
    extract::ConnectInfo,
    http::Request,
    Router,
};
use tower::ServiceExt;

use super::*;
use crate::{http::recipient, test_support::TEST_DOOR_KEY, EdgeHttpConfig};

async fn visit(
    router: &Router,
    token: &str,
    action: &str,
    body: Value,
    peer: &str,
    forwarded: &str,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .uri(format!("/api/v1/public/share-links/{token}{action}"))
        .method(if action.is_empty() {
            Method::GET
        } else {
            Method::POST
        })
        .extension(ConnectInfo(peer.parse::<SocketAddr>().unwrap()))
        .header("host", "bittery.test")
        .header("bittery-door", TEST_DOOR_KEY)
        .header("cookie", format!("__Host-bittery-door={TEST_DOOR_KEY}"))
        .header("x-forwarded-for", forwarded)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    assert!(response.headers()["cache-control"]
        .to_str()
        .unwrap()
        .starts_with("no-store"));
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

async fn ask(router: &Router, token: &str, action: &str) -> (StatusCode, Value) {
    visit(
        router,
        token,
        action,
        Value::Null,
        "127.0.0.1:8080",
        "192.0.2.1",
    )
    .await
}

async fn create(app: &ApiTestApp, actor: &ShareActorFixture, op: &'static str) -> ApiTestResponse {
    let session = app.issue_session(&actor.user_id).await;
    app.api_json(
        Method::POST,
        &format!("/api/v1/items/{}/share-links", actor.item_id),
        Some(json!({
            "tokenHash": hash_token(op),
            "accessMode": "anyone",
            "isOneTimeUse": true,
            "expiresIn": "1day",
            "encryptedItemData": "data",
            "encryptionIv": "iv"
        })),
        share_operation_headers(&session.token, op),
    )
    .await
}

#[tokio::test]
async fn recipient_origin_changes_new_links_but_keeps_the_server_address_private() {
    with_api_test_app("share_origin", |app| async move {
        let actor = build_share_actor_fixture(&app.pool).await;
        let old = create(&app, &actor, "before-sharing").await;
        assert_eq!(
            old.body["result"]["baseShareUrl"],
            "https://bittery.test/share/"
        );
        let published = app.restarted_with(&[
            ("SHARE_LINK_URL", "https://share.example/"),
            ("BITTERY_WEB_DIR", "web"),
        ]);
        let repeated = create(&published, &actor, "before-sharing").await;
        assert_eq!(repeated.body, old.body);
        let new = create(&published, &actor, "after-sharing").await;
        assert_eq!(
            new.body["result"]["baseShareUrl"],
            "https://share.example/share/"
        );
        let address = published
            .api_json(Method::GET, "/api/v1/door", None, HeaderMap::new())
            .await;
        assert_eq!(
            address.body["address"],
            format!("https://bittery.test/open#{TEST_DOOR_KEY}")
        );
    })
    .await;
}

#[tokio::test]
async fn recipient_access_is_one_decision_for_both_addresses() {
    with_api_test_app("share_public_policy", |app| async move {
        let links = build_share_router_fixture(&app.pool).await;
        let folder = recipient::fixture();
        let private = crate::create_app(app.state.clone(), EdgeHttpConfig::default());
        let public = recipient::router(&app.state, &folder.path().join("recipient"), None).unwrap();
        let active = share_token('1');
        let expired = share_token('3');
        query("UPDATE share_link SET expires_at = now() - interval '1 minute' WHERE id = $1")
            .bind(&links.member_link_id)
            .execute(&app.pool)
            .await
            .unwrap();

        let token = &links.one_time_token;
        let (one, two) = tokio::join!(
            ask(&private, token, "/accesses"),
            ask(&public, token, "/accesses")
        );
        assert_ne!(one.0.is_success(), two.0.is_success());
        for router in [&private, &public] {
            assert_eq!(
                ask(router, &active, "/accesses").await.1["encryptedItemData"],
                FIXTURE_ENCRYPTED_ITEM_DATA
            );
            for (token, reason) in [
                (&links.revoked_token, "revoked"),
                (&expired, "expired"),
                (&links.one_time_token, "exhausted"),
            ] {
                assert_eq!(ask(router, token, "").await.1["reason"], reason);
                assert!(!ask(router, token, "/accesses").await.0.is_success());
            }
        }
        let restricted = &links.email_link_token;
        assert!(!ask(&public, restricted, "/accesses").await.0.is_success());
        let verified = visit(
            &public,
            restricted,
            "/email-accesses",
            json!({"email":links.allowed_email,"code":links.verification_code}),
            "127.0.0.1:9999",
            "",
        )
        .await;
        assert_eq!(verified.0, StatusCode::OK, "{}", verified.1);
        let sent = visit(
            &public,
            restricted,
            "/email-verifications",
            json!({"email":links.allowed_email}),
            "127.0.0.1:9999",
            "",
        )
        .await;
        assert_eq!(sent.0, StatusCode::ACCEPTED, "{}", sent.1);

        crate::domains::door::set_share_links_open(&app.pool, &links.owner_user_id, false)
            .await
            .unwrap();
        let session = app.issue_session(&links.owner_user_id).await;
        let history = app
            .api_json(
                Method::GET,
                &format!("/api/v1/items/{}/share-links", links.item_id),
                None,
                authenticated_json_headers(&session.token),
            )
            .await;
        assert_eq!(history.body["baseShareUrl"], "");
        assert!(!history.body["links"].as_array().unwrap().is_empty());
        let actor = ShareActorFixture {
            user_id: links.owner_user_id.clone(),
            item_id: links.item_id.clone(),
        };
        let creation = create(&app, &actor, "off").await;
        assert_eq!(creation.status, StatusCode::FORBIDDEN);
        assert_eq!(creation.body["code"], "SHARE_LINKS_DISABLED");
        for router in [&private, &public] {
            for action in ["", "/accesses", "/email-accesses", "/email-verifications"] {
                let (status, error) = ask(router, &active, action).await;
                assert_eq!(status, StatusCode::FORBIDDEN);
                assert_eq!(error["code"], "SERVER_CLOSED");
                assert_eq!(
                    error["detail"],
                    "Share links are turned off on this server."
                );
            }
        }
        crate::domains::door::set_share_links_open(&app.pool, &links.owner_user_id, true)
            .await
            .unwrap();
        assert_eq!(ask(&public, &active, "").await.1["valid"], true);
    })
    .await;
}

#[tokio::test]
async fn recipient_budget_is_shared_and_only_the_named_proxy_can_supply_a_visitor() {
    with_api_test_app("share_public_limits", |app| async move {
        build_share_router_fixture(&app.pool).await;
        let folder = recipient::fixture();
        let private = crate::create_app(app.state.clone(), EdgeHttpConfig::default());
        let public = recipient::router(
            &app.state,
            &folder.path().join("recipient"),
            Some("127.0.0.1".parse().unwrap()),
        )
        .unwrap();
        let token = share_token('1');
        let access = async |router: &Router, peer: &str, forwarded: &str| {
            visit(router, &token, "", Value::Null, peer, forwarded)
                .await
                .0
        };
        assert_eq!(
            access(&private, "192.0.2.1:1000", "192.0.2.2").await,
            StatusCode::OK
        );
        let result =
            query("UPDATE rate_limit_state SET count = $1 WHERE scope = $2 AND key = '192.0.2.1'")
                .bind(rate_limit::SHARE_LINK_LIMIT.max as i32)
                .bind(rate_limit::SCOPE_SHARE_LINK_IP)
                .execute(&app.pool)
                .await
                .unwrap();
        assert_eq!(result.rows_affected(), 1);
        assert_eq!(
            access(&public, "127.0.0.1:1234", "192.0.2.2, 192.0.2.1").await,
            StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(
            access(&public, "192.0.2.1:1234", "192.0.2.2").await,
            StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(
            access(&public, "127.0.0.1:1234", "192.0.2.2").await,
            StatusCode::OK
        );
    })
    .await;
}

#[tokio::test]
async fn recipient_creation_requires_an_active_listener_in_desktop() {
    let current = std::sync::Arc::new(std::sync::RwLock::new(None));
    let setting = current.clone();
    with_api_test_app_state(
        "share_desktop",
        move |state| {
            let mut config = Config::for_test_with(&[("WEB_APP_URL", "http://127.0.0.1:0")]);
            config.server.share_links = crate::config::share_links::ShareLinks::Desktop(setting);
            crate::test_support::with_test_config_value(state, config)
        },
        |laptop| async move {
            let actor = build_share_actor_fixture(&laptop.pool).await;
            assert_eq!(
                create(&laptop, &actor, "laptop-off").await.status,
                StatusCode::BAD_REQUEST
            );
            *current.write().unwrap() = Some("https://laptop.example".into());
            let enabled = create(&laptop, &actor, "laptop-share").await;
            assert_eq!(
                enabled.body["result"]["baseShareUrl"],
                "https://laptop.example/share/"
            );
        },
    )
    .await;
}

/// pnpm --filter web build:recipient
/// cargo test --manifest-path apps/server/Cargo.toml recipient_behind_caddy -- --ignored --nocapture
#[tokio::test]
#[ignore = "needs the recipient build, Caddy, openssl, NSS certutil and Playwright Firefox"]
async fn recipient_behind_caddy() {
    use crate::app::share_listener::ShareService;
    use base64::{engine::general_purpose::STANDARD, Engine};
    use bittery_crypto_core::{encrypt, generate_encryption_key};
    use tokio::{io::AsyncWriteExt, process::Command};

    let web = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../web");
    let build = web.join("dist");
    let settings = [
        ("BITTERY_WEB_DIR", build.to_str().unwrap()),
        ("WEB_APP_URL", "https://private.example.test"),
        ("HOST", "127.0.0.1"),
        ("SHARE_LINK_URL", "https://share.example.test:57253"),
        ("SHARE_LINK_PORT", "57251"),
        ("SHARE_LINK_PROXY_IP", "127.0.0.1"),
    ];
    with_api_test_app_state(
        "recipient_browser",
        |state| with_test_config(state, &settings),
        |app| async move {
            let service = ShareService::start(&app.state).await.unwrap().unwrap();
            let actor = build_share_actor_fixture(&app.pool).await;
            let session = app.issue_session(&actor.user_id).await;
            let key = generate_encryption_key();
            let item = r#"{"category":"login","title":"Synthetic login","password":"synthetic"}"#;
            let sealed = encrypt(item, &key).unwrap();
            let token = generate_secure_token();
            let body = json!({
                "tokenHash": hash_token(&token),
                "accessMode": "anyone",
                "isOneTimeUse": true,
                "expiresIn": "1day",
                "encryptedItemData": sealed.ciphertext,
                "encryptionIv": sealed.iv
            });
            let created = app
                .api_json(
                    Method::POST,
                    &format!("/api/v1/items/{}/share-links", actor.item_id),
                    Some(body),
                    share_operation_headers(&session.token, "browser-recipient"),
                )
                .await;
            let base = created.body["result"]["baseShareUrl"].as_str().unwrap();
            let link = format!("{base}{token}#{}", STANDARD.encode(key));
            let mut browser = Command::new("node")
                .current_dir(web)
                .arg("scripts/recipient-browser.mjs")
                .stdin(std::process::Stdio::piped())
                .kill_on_drop(true)
                .spawn()
                .unwrap();
            browser
                .stdin
                .take()
                .unwrap()
                .write_all(link.as_bytes())
                .await
                .unwrap();
            let status = browser.wait().await.unwrap();
            service.shutdown().await;
            assert!(status.success());
        },
    )
    .await;
}
