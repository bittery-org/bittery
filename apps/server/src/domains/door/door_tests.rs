//! What somebody hears from the Server who does not know the secret part of its address.
use std::{
    collections::BTreeSet,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

use axum::{
    body::{to_bytes, Body, Bytes},
    http::{header, HeaderMap, Method, Request, StatusCode},
    response::Response,
    Router,
};
use regex::Regex;
use serde_json::{json, Value};
use tower::ServiceExt;

use super::DoorKey;
use crate::{
    create_app,
    test_support::{
        assign_user_to_team, authenticated_json_headers, seed_team, seed_user, with_api_test_app,
        ApiTestApp, TEST_DOOR_KEY,
    },
    AppState, EdgeHttpConfig,
};

const METHODS: [Method; 6] = [
    Method::GET,
    Method::HEAD,
    Method::POST,
    Method::PUT,
    Method::PATCH,
    Method::DELETE,
];

/// Everything that answers without the secret. Whoever adds a line opens the Server a bit further.
const OPEN: [(&str, &[Method]); 7] = [
    ("/", &[Method::GET, Method::HEAD]),
    ("/healthz", &[Method::GET, Method::HEAD]),
    ("/api/meta", &[Method::GET, Method::HEAD]),
    (
        "/api/v1/public/share-links/{token}",
        &[Method::GET, Method::HEAD],
    ),
    (
        "/api/v1/public/share-links/{token}/accesses",
        &[Method::POST],
    ),
    (
        "/api/v1/public/share-links/{token}/email-verifications",
        &[Method::POST],
    ),
    (
        "/api/v1/public/share-links/{token}/email-accesses",
        &[Method::POST],
    ),
];

fn is_open(method: &Method, route: &str) -> bool {
    OPEN.iter()
        .any(|(open, methods)| *open == route && methods.contains(method))
}

fn server(state: &AppState) -> Router {
    create_app(state.clone(), EdgeHttpConfig::default())
}

/// The router itself names its routes, so none can be forgotten here.
fn every_route(router: &Router) -> BTreeSet<String> {
    let path = Regex::new(r#"RouteId\(\d+\): "(/[^"]*)""#).unwrap();
    let text = format!("{router:?}");
    path.captures_iter(&text)
        .map(|found| found[1].to_owned())
        .collect()
}

fn as_path(route: &str) -> String {
    let parameter = Regex::new(r"\{[^}]*\}").unwrap();
    parameter.replace_all(route, "x").into_owned()
}

/// Notes whether somebody read it.
fn watched_body(was_read: &Arc<AtomicBool>) -> Body {
    let was_read = was_read.clone();
    Body::from_stream(async_stream::stream! {
        was_read.store(true, Ordering::SeqCst);
        yield Ok::<_, std::convert::Infallible>(Bytes::from_static(b"{}"));
    })
}

async fn send(
    router: &Router,
    method: Method,
    uri: &str,
    headers: &[(&str, &str)],
    body: Body,
) -> Response {
    let mut request = Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = request.body(body).unwrap();
    router.clone().oneshot(request).await.unwrap()
}

async fn get(router: &Router, uri: &str, headers: &[(&str, &str)]) -> Response {
    send(router, Method::GET, uri, headers, Body::empty()).await
}

async fn code(response: Response) -> Option<String> {
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body: Value = serde_json::from_slice(&bytes).ok()?;
    body["code"].as_str().map(str::to_owned)
}

async fn is_closed(response: Response) -> bool {
    response.status() == StatusCode::FORBIDDEN
        && code(response).await.as_deref() == Some("SERVER_CLOSED")
}

#[tokio::test]
async fn without_the_secret_every_route_gives_the_same_closed_answer() {
    // This state has no database, so whatever asked it would answer something else.
    let router = server(&AppState::database_free_test());
    let routes = every_route(&router);
    let documented: Value = serde_json::from_str(&crate::openapi_json()).unwrap();
    for path in documented["paths"].as_object().unwrap().keys() {
        assert!(routes.contains(path), "the walk misses {path}");
    }
    for path in ["/", "/healthz", "/cdn/{*key}", "/favicon/{domain}"] {
        assert!(routes.contains(path), "the walk misses {path}");
    }

    let mut answers = BTreeSet::new();
    for route in &routes {
        for method in METHODS {
            if is_open(&method, route) {
                continue;
            }
            let was_read = Arc::new(AtomicBool::new(false));
            let json = [("content-type", "application/json")];
            let body = watched_body(&was_read);
            let response = send(&router, method.clone(), &as_path(route), &json, body).await;
            assert_eq!(response.status(), StatusCode::FORBIDDEN, "{method} {route}");
            let cache = response.headers()[header::CACHE_CONTROL].to_str().unwrap();
            assert!(cache.starts_with("no-store"), "{method} {route}: {cache}");
            assert!(!was_read.load(Ordering::SeqCst), "{method} {route}");
            // The router names the methods of a path by itself, and here it does not.
            assert_eq!(response.headers()[header::ALLOW], "", "{method} {route}");
            if method == Method::HEAD {
                continue;
            }
            let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
            let mut body: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(body["code"], "SERVER_CLOSED", "{method} {route}");
            // Only these two differ, and they are random.
            body["requestId"] = json!(null);
            body["instance"] = json!(null);
            answers.insert(body.to_string());
        }
    }
    assert_eq!(answers.len(), 1, "{answers:?}");
}

/// Browsers ask this before a request and cannot send the secret with it.
#[tokio::test]
async fn the_question_for_the_methods_has_one_answer_for_every_path() {
    let router = server(&AppState::database_free_test());
    let mut answers = BTreeSet::new();
    for route in every_route(&router)
        .iter()
        .map(String::as_str)
        .chain(["/nothing"])
    {
        let path = as_path(route);
        let response = send(&router, Method::OPTIONS, &path, &[], Body::empty()).await;
        assert_eq!(response.status(), StatusCode::NO_CONTENT, "{route}");
        let methods = response.headers()[header::ALLOW].to_str().unwrap();
        answers.insert(methods.to_owned());
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert!(body.is_empty(), "{route}");
    }
    assert_eq!(answers.len(), 1, "{answers:?}");
}

#[tokio::test]
async fn slashes_dots_and_unknown_paths_lead_nowhere() {
    let router = server(&AppState::database_free_test());
    for path in [
        "/api/v1/share-links/",
        "//api/v1/share-links",
        "/api//meta",
        "/api/meta/",
        "/api/meta%2F..%2Fv1%2Fshare-links",
        "/api/meta/../v1/share-links",
        "/api/%6Deta",
        "/healthz/../api/v1/share-links",
        "/healthz%2F..%2Fapi%2Fv1%2Fshare-links",
        "/healthz/",
        "/api/v1/public/share-links",
        "/api/v1/public/share-links/",
        "/api/v1/public/share-links/x/../../../share-links",
        "/api/v1/public/share-links/x/%2e%2e/%2e%2e/%2e%2e/share-links",
        "/api/v1/public/share-links/x/accesses/..",
        "/api/v1/public%2Fshare-links%2Fx",
        "/API/META",
        "/api/v1",
        "/api",
        "/sync/events",
        "/nothing",
    ] {
        let response = get(&router, path, &[]).await;
        assert!(is_closed(response).await, "{path}");
    }
}

#[tokio::test]
async fn an_encoded_slash_stays_in_the_token_of_a_share_link() {
    with_api_test_app("door_share_token", |app| async move {
        let router = server(&app.state);
        for path in [
            "/api/v1/public/share-links/x%2F..%2F..%2F..%2Fshare-links",
            "/api/v1/public/share-links/..%2F..%2Fshare-links",
            "/api/v1/public/share-links/%2e%2e",
        ] {
            let response = get(&router, path, &[]).await;
            assert!(!response.status().is_success(), "{path}");
            let code = code(response).await;
            assert_ne!(code.as_deref(), Some("UNAUTHORIZED"), "{path}");
        }
    })
    .await;
}

#[tokio::test]
async fn with_the_secret_every_route_answers_and_so_do_the_open_ones_without() {
    with_api_test_app("door_open", |app| async move {
        let router = server(&app.state);
        let secret = [("bittery-door", TEST_DOOR_KEY)];
        for route in every_route(&router) {
            // The rate limits of the Server do not belong to this test.
            for method in [Method::GET, Method::DELETE] {
                let uri = as_path(&route);
                let response = send(&router, method, &uri, &secret, Body::empty()).await;
                assert!(!is_closed(response).await, "{route}");
            }
        }
        for (route, methods) in OPEN {
            for method in methods {
                let uri = as_path(route);
                let response = send(&router, method.clone(), &uri, &[], Body::empty()).await;
                assert_ne!(response.status(), StatusCode::FORBIDDEN, "{method} {route}");
            }
        }
    })
    .await;
}

#[tokio::test]
async fn the_header_and_the_cookie_open_and_nothing_similar_does() {
    let router = server(&AppState::database_free_test());
    let tries = |name: &'static str, value: String| {
        let router = router.clone();
        async move {
            let headers = [(name, value.as_str())];
            // Without a Session this route asks no database.
            let response = get(&router, "/api/v1/users/me", &headers).await;
            !is_closed(response).await
        }
    };
    let loose = TEST_DOOR_KEY.replace('-', "").to_uppercase();
    assert!(tries("bittery-door", TEST_DOOR_KEY.into()).await);
    assert!(tries("bittery-door", loose).await);
    let cookie = format!("theme=dark; __Host-bittery-door={TEST_DOOR_KEY}; a=b");
    assert!(tries("cookie", cookie).await);

    let pictures = DoorKey::parse(TEST_DOOR_KEY).unwrap().pictures;
    for (name, value) in [
        ("bittery-door", String::new()),
        ("bittery-door", TEST_DOOR_KEY[..19].into()),
        ("bittery-door", format!("{TEST_DOOR_KEY}t")),
        ("bittery-door", "test-test-test-test-tesu".into()),
        ("bittery-door", pictures),
        ("cookie", format!("bittery-door={TEST_DOOR_KEY}")),
        ("cookie", format!("x__Host-bittery-door={TEST_DOOR_KEY}")),
        ("authorization", format!("Bearer {TEST_DOOR_KEY}")),
        ("referer", format!("https://bittery.test/{TEST_DOOR_KEY}")),
    ] {
        assert!(!tries(name, value.clone()).await, "{name}: {value}");
    }
    let in_the_path = format!("/api/v1/users/me?k={TEST_DOOR_KEY}&bittery-door={TEST_DOOR_KEY}");
    assert!(is_closed(get(&router, &in_the_path, &[]).await).await);
}

#[tokio::test]
async fn the_key_for_pictures_opens_pictures_and_nothing_else() {
    let router = server(&AppState::database_free_test());
    let key = DoorKey::parse(TEST_DOOR_KEY).unwrap().pictures;
    let picture = "/cdn/teams/team/picture.png";
    let opened = get(&router, &format!("{picture}?k={key}"), &[]).await;
    assert_ne!(opened.status(), StatusCode::FORBIDDEN);
    // This one is no website, so nobody is asked for its icon.
    let icon = get(&router, &format!("/favicon/-?v=2&k={key}"), &[]).await;
    assert_eq!(icon.status(), StatusCode::NOT_FOUND);

    let closed = [
        format!("{picture}?k={}", &key[1..]),
        format!("{picture}?k={TEST_DOOR_KEY}"),
        format!("{picture}?key={key}"),
        format!("/api/v1/share-links?k={key}"),
        format!("/api/v1/door?k={key}"),
    ];
    for uri in closed {
        assert!(is_closed(get(&router, &uri, &[]).await).await, "{uri}");
    }
    let written = send(
        &router,
        Method::POST,
        &format!("{picture}?k={key}"),
        &[],
        Body::empty(),
    )
    .await;
    assert!(is_closed(written).await);
}

/// Core derives the same one, see `door.rs` there.
#[test]
fn the_key_for_pictures_stays_the_same() {
    assert_eq!(
        DoorKey::parse("k7qm-x2pd-9rtw-h4vz-c3nb").unwrap().pictures,
        "e6e5a551348a42fa58c64124e27c137528124eb871d3bba04fcb5ddc3f13773d"
    );
}

#[test]
fn a_secret_has_twenty_signs_that_nobody_confuses() {
    for wrong in [
        "",
        "k7qm-x2pd-9rtw-h4vz-c3n",
        "k7qm-x2pd-9rtw-h4vz-c3nbb",
        "k7qm-x2pd-9rtw-h4vz-c3n1",
        "k7qm x2pd 9rtw h4vz c3nb",
        "k7qm-x2pd-9rtw-h4vz-c3nü",
    ] {
        assert!(DoorKey::parse(wrong).is_none(), "{wrong}");
    }
    let shown = DoorKey::parse(" K7QMX2PD9RTWH4VZC3NB\n").unwrap().shown();
    assert_eq!(shown, "k7qm-x2pd-9rtw-h4vz-c3nb");
}

#[tokio::test]
async fn a_browser_gets_the_cookie_only_for_the_secret_and_keeps_it_with_its_session() {
    with_api_test_app("door_cookie", |app| async move {
        seed_user(&app.pool, "alice", "Alice", "alice@example.com").await;
        let router = server(&app.state);
        let open = |headers: Vec<(&'static str, String)>| {
            let router = router.clone();
            async move {
                let headers: Vec<_> = headers.iter().map(|(n, v)| (*n, v.as_str())).collect();
                send(&router, Method::POST, "/api/v1/door", &headers, Body::empty()).await
            }
        };
        assert!(is_closed(open(vec![]).await).await);
        let answer = open(vec![("bittery-door", TEST_DOOR_KEY.into())]).await;
        assert_eq!(answer.status(), StatusCode::NO_CONTENT);
        let cookie = format!(
            "__Host-bittery-door={TEST_DOOR_KEY}; Path=/; Max-Age=34560000; Secure; HttpOnly; SameSite=Lax"
        );
        assert_eq!(answer.headers()[header::SET_COOKIE], cookie);

        let token = format!("Bearer {}", app.issue_session("alice").await.token);
        let refresh = |name: &'static str, value: String| {
            let (router, token) = (router.clone(), token.clone());
            async move {
                let headers = [("authorization", token.as_str()), (name, value.as_str())];
                let path = "/api/v1/sessions/current/refresh";
                send(&router, Method::POST, path, &headers, Body::empty()).await
            }
        };
        // An app has no cookie and gets none.
        let app_answer = refresh("bittery-door", TEST_DOOR_KEY.into()).await;
        assert!(!app_answer.headers().contains_key(header::SET_COOKIE));
        let sent = format!("__Host-bittery-door={TEST_DOOR_KEY}");
        let renewed = refresh("cookie", sent).await;
        assert_eq!(renewed.status(), StatusCode::OK);
        assert_eq!(renewed.headers()[header::SET_COOKIE], cookie);
    })
    .await;
}

async fn ask(
    app: &ApiTestApp,
    user: &str,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> crate::test_support::ApiTestResponse {
    let headers = authenticated_json_headers(&app.issue_session(user).await.token);
    app.api_json(method, path, body, headers).await
}

#[tokio::test]
async fn people_of_the_server_read_its_address_and_only_administrators_close_share_links() {
    with_api_test_app("door_share_links", |app| async move {
        seed_user(&app.pool, "alice", "Alice", "alice@example.com").await;
        seed_user(&app.pool, "carol", "Carol", "carol@example.com").await;
        seed_team(&app.pool, "team", "Team", "alice", "organization").await;
        assign_user_to_team(&app.pool, "alice", "team", "owner").await;
        assign_user_to_team(&app.pool, "carol", "team", "member").await;
        // Dave left the Team and owns a personal one now.
        seed_user(&app.pool, "dave", "Dave", "dave@example.com").await;
        seed_team(&app.pool, "own", "Dave", "dave", "personal").await;
        assign_user_to_team(&app.pool, "dave", "own", "owner").await;

        let address = format!("https://bittery.test/open#{TEST_DOOR_KEY}");
        // A kit is written before its Account is there.
        let read = app
            .api_json(Method::GET, "/api/v1/door", None, HeaderMap::new())
            .await;
        assert_eq!(
            read.body,
            json!({ "address": address, "shareLinksOpen": true })
        );

        let router = server(&app.state);
        let link = "/api/v1/public/share-links/abcdefghijklmnopqrstuvwxyzABCDEF";
        assert!(!is_closed(get(&router, link, &[]).await).await);
        let path = "/api/v1/door/share-links";
        let close = || Some(json!({ "open": false }));
        for user in ["carol", "dave"] {
            let refused = ask(&app, user, Method::PUT, path, close()).await;
            assert_eq!(refused.status, StatusCode::FORBIDDEN, "{user}");
        }
        assert!(!is_closed(get(&router, link, &[]).await).await);

        let closed = ask(&app, "alice", Method::PUT, path, close()).await;
        assert_eq!(closed.status, StatusCode::OK, "{}", closed.body);
        assert!(is_closed(get(&router, link, &[]).await).await);
        let own_people = [("bittery-door", TEST_DOOR_KEY)];
        assert!(is_closed(get(&router, link, &own_people).await).await);
        let read = ask(&app, "carol", Method::GET, "/api/v1/door", None).await;
        assert_eq!(read.body["shareLinksOpen"], false);

        let open = Some(json!({ "open": true }));
        ask(&app, "alice", Method::PUT, path, open).await;
        assert!(!is_closed(get(&router, link, &[]).await).await);
    })
    .await;
}

/// The public listener starts from a separate router. Walk its own inventory
/// and everything on the private one, with credentials and both Host values.
#[tokio::test]
async fn recipient_listener_has_no_route_into_the_private_server() {
    use crate::{
        app::share_listener::ShareService, http::recipient, test_support::with_test_config,
    };

    let folder = recipient::fixture();
    let reserved = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = reserved.local_addr().unwrap();
    let state = with_test_config(
        AppState::database_free_test(),
        &[
            ("BITTERY_WEB_DIR", folder.path().to_str().unwrap()),
            ("HOST", "127.0.0.1"),
            ("SHARE_LINK_URL", "https://share.example.com"),
            ("SHARE_LINK_PORT", &address.port().to_string()),
        ],
    );
    let assets = folder.path().join("recipient");
    std::fs::write(assets.join("private.js"), "private").unwrap();
    let public = recipient::router(&state, &assets, None).unwrap();
    let private = every_route(&server(&state));
    let documented: Value = serde_json::from_str(&crate::openapi_json()).unwrap();
    for path in documented["paths"].as_object().unwrap().keys() {
        assert!(private.contains(path), "the walk misses {path}");
    }
    let files = [
        "/share/{token}",
        "/recipient/recipient.js",
        "/recipient/recipient.css",
        "/recipient/index_bg.wasm",
        "/recipient/InterVariable.woff2",
        "/recipient/GeistMono-Latin.woff2",
        "/recipient/GeistMono-LatinExt.woff2",
    ];
    // Axum lists its built-in 404 handlers on even an empty router. Both
    // the root and arbitrary unmatched paths must still fail over HTTP.
    let expected: BTreeSet<_> = files
        .into_iter()
        .chain(OPEN[3..].iter().map(|(route, _)| *route))
        .map(String::from)
        .chain(every_route(&Router::new()))
        .collect();
    assert_eq!(every_route(&public), expected);
    drop(reserved);
    let listener = ShareService::start(&state).await.unwrap().unwrap();
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let cookie = format!("__Host-bittery-door={TEST_DOOR_KEY}");
    for host in ["bittery.test", "share.example.com"] {
        let headers = [
            ("host", host),
            ("bittery-door", TEST_DOOR_KEY),
            ("cookie", &cookie),
            ("authorization", "Bearer synthetic"),
        ];
        for route in private.iter().map(String::as_str).chain(files).chain([
            "/open",
            "/login",
            "/vaults",
            "/invite",
            "/index.html",
            "/assets/app.js",
            "/recipient/private.js",
            "/recipient/../files/index.html",
            "/recipient/%2e%2e%2findex.html",
            "/share/foo",
            "/share/%2F",
            "/share/x/../login",
            "/site.webmanifest",
        ]) {
            for method in METHODS.into_iter().chain([Method::OPTIONS, Method::TRACE]) {
                // Database-backed recipient tests also require each operation to work.
                if route.starts_with("/api/v1/public/share-links/") && is_open(&method, route) {
                    continue;
                }
                let uri =
                    as_path(route).replace("/share/x", "/share/abcdefghijklmnopqrstuvwxyzABCDEF");
                let mut request = client.request(method.clone(), format!("http://{address}{uri}"));
                for (name, value) in headers {
                    request = request.header(name, value);
                }
                let response = request.send().await.unwrap();
                let asset = files.contains(&route) && matches!(method, Method::GET | Method::HEAD);
                if asset {
                    assert_eq!(response.status(), StatusCode::OK, "{method} {route}");
                    assert_eq!(response.headers()[header::REFERRER_POLICY], "no-referrer");
                    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
                    assert!(!response.headers().contains_key(header::SET_COOKIE));
                    let body = response.bytes().await.unwrap();
                    assert!(!String::from_utf8_lossy(&body).contains("bittery.test"));
                } else {
                    assert!(
                        matches!(
                            response.status(),
                            StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED
                        ),
                        "{host} {method} {route}: {}",
                        response.status()
                    );
                }
            }
        }
    }
    listener.shutdown().await;
}
