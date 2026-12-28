//! What the Server hands to a mail server, through the routes.
use std::sync::Arc;

use axum::http::{header::ACCEPT_LANGUAGE, HeaderMap, HeaderValue, Method, StatusCode};
use serde_json::{json, Value};
use sqlx::{query, PgPool};
use time::{Duration, OffsetDateTime};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
    sync::{mpsc, Semaphore},
};

use crate::{
    db::events::hash_token,
    domains::auth::email::emailed_code_capture,
    test_support::{
        assign_user_to_team, authenticated_json_headers, seed_item, seed_team, seed_user,
        seed_vault, with_api_test_app_state, with_test_config, ApiTestApp, ApiTestResponse,
    },
    AppState,
};

const SHARE_TOKEN: &str = "0123456789abcdefghijklmnopqrstuv";

/// A mail server on this computer. It greets nobody before it is opened.
struct MailServer {
    port: String,
    open: Arc<Semaphore>,
    received: mpsc::UnboundedReceiver<String>,
}

impl MailServer {
    /// Answers the commands in `answers` with that line, and every other one with success. The first
    /// `busy` connections are turned away.
    async fn start(answers: &'static [(&'static str, &'static str)], mut busy: usize) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port().to_string();
        let open = Arc::new(Semaphore::new(0));
        let (sender, received) = mpsc::unbounded_channel();
        let gate = Arc::clone(&open);
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let is_busy = busy > 0;
                busy = busy.saturating_sub(1);
                let (gate, sender) = (Arc::clone(&gate), sender.clone());
                tokio::spawn(async move {
                    let _open = gate.acquire().await.unwrap();
                    // The other side may hang up at any time.
                    let _ = converse(stream, answers, is_busy, &sender).await;
                });
            }
        });
        Self {
            port,
            open,
            received,
        }
    }

    fn open(&self) {
        self.open.add_permits(100);
    }

    /// The next conversation that ended, as the lines that the Server sent.
    async fn next(&mut self) -> String {
        tokio::time::timeout(std::time::Duration::from_secs(20), self.received.recv())
            .await
            .expect("a mail should arrive")
            .unwrap()
    }
}

async fn converse(
    stream: TcpStream,
    answers: &[(&str, &str)],
    is_busy: bool,
    received: &mpsc::UnboundedSender<String>,
) -> std::io::Result<()> {
    let mut stream = BufReader::new(stream);
    if is_busy {
        return stream.write_all(b"421 busy\r\n").await;
    }
    stream.write_all(b"220 ready\r\n").await?;
    let (mut heard, mut in_mail) = (String::new(), false);
    loop {
        let mut line = String::new();
        if stream.read_line(&mut line).await? == 0 {
            let _ = received.send(heard);
            return Ok(());
        }
        heard.push_str(&line);
        let line = line.trim_end();
        if in_mail && line != "." {
            continue;
        }
        let answer = match answers
            .iter()
            .find(|(command, _)| line.starts_with(command))
        {
            Some((_, answer)) => answer,
            None if line == "DATA" => "354 go on",
            None => "250 fine",
        };
        in_mail = line == "DATA";
        stream.write_all(format!("{answer}\r\n").as_bytes()).await?;
    }
}

/// The header and the text of a mail, decoded.
fn field<'a>(mail: &'a str, name: &str) -> &'a str {
    mail.lines()
        .find_map(|line| line.strip_prefix(name))
        .unwrap_or_else(|| panic!("{name} is missing in {mail}"))
        .trim()
}

fn sends_through(port: &str, more: &[(&str, &str)]) -> impl Fn(AppState) -> AppState {
    let mut settings = vec![
        (
            "BITTERY_ENABLE_DEV_AUTH_STUBS".to_owned(),
            "false".to_owned(),
        ),
        ("SMTP_HOST".to_owned(), "127.0.0.1".to_owned()),
        ("SMTP_PORT".to_owned(), port.to_owned()),
        (
            "MAIL_FROM".to_owned(),
            "Bittery <bittery@example.com>".to_owned(),
        ),
    ];
    settings.extend(more.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())));
    move |state| {
        let settings: Vec<_> = settings.iter().map(|(k, v)| (&**k, &**v)).collect();
        with_test_config(state, &settings)
    }
}

/// Alice runs the Server, has a Recovery Key and shared an Item with Bob, who has no Account.
async fn seed(pool: &PgPool) {
    seed_user(pool, "alice", "Alice", "alice@example.com").await;
    seed_team(pool, "team", "Team", "alice", "organization").await;
    assign_user_to_team(pool, "alice", "team", "owner").await;
    query("UPDATE \"user\" SET encrypted_master_key = 'sealed' WHERE id = 'alice'")
        .execute(pool)
        .await
        .unwrap();
    seed_vault(pool, "vault", "Vault", "personal", "alice", None).await;
    seed_item(pool, "item", "vault", "login", "data", "iv", "alice").await;
    query("INSERT INTO share_link (id, item_id, created_by_id, token_hash, access_mode, encrypted_item_data, encryption_iv, expires_at, allowed_email) VALUES ('link', 'item', 'alice', $1, 'email-restricted', 'data', 'iv', $2, 'bob@example.com')")
        .bind(hash_token(SHARE_TOKEN))
        .bind(OffsetDateTime::now_utc() + Duration::days(1))
        .execute(pool)
        .await
        .unwrap();
}

async fn post(
    app: &ApiTestApp,
    user: Option<&str>,
    path: &str,
    body: Value,
    language: &'static str,
) -> ApiTestResponse {
    let mut headers = match user {
        Some(user) => authenticated_json_headers(&app.issue_session(user).await.token),
        None => HeaderMap::from_iter([(
            axum::http::header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        )]),
    };
    headers.insert(ACCEPT_LANGUAGE, HeaderValue::from_static(language));
    let answer = app
        .api_json_proved(
            Method::POST,
            &format!("/api/v1/{path}"),
            Some(body),
            headers,
        )
        .await;
    answer.assert_contract_status();
    answer
}

async fn request_recovery(app: &ApiTestApp, email: &str) -> ApiTestResponse {
    let body = json!({ "email": email });
    post(app, None, "auth/recovery-verifications", body, "de-DE,de").await
}

async fn newest_code(pool: &PgPool, email: &str) -> String {
    let id: String = sqlx::query_scalar(
        "SELECT id FROM verification_code WHERE email = $1 ORDER BY created_at DESC LIMIT 1",
    )
    .bind(email)
    .fetch_one(pool)
    .await
    .unwrap();
    emailed_code_capture::latest(&id).unwrap()
}

#[tokio::test]
async fn every_mail_goes_out_after_the_answer() {
    // The first attempt is turned away, so one mail also shows that it is tried again.
    let mut server = MailServer::start(&[], 1).await;
    let settings = sends_through(&server.port, &[("SMTP_TLS", "none")]);
    with_api_test_app_state("mail_all", settings, |app| async move {
        seed(&app.pool).await;

        // The mail server is still closed, so none of these answers can have waited for it.
        let recovery = request_recovery(&app, "alice@example.com").await;
        assert_eq!(recovery.status, StatusCode::ACCEPTED);
        let recovery_code = newest_code(&app.pool, "alice@example.com").await;
        let share = post(
            &app,
            None,
            &format!("public/share-links/{SHARE_TOKEN}/email-verifications"),
            json!({ "email": "bob@example.com" }),
            "fr",
        )
        .await;
        assert_eq!(share.status, StatusCode::ACCEPTED, "{}", share.body);
        let share_code = newest_code(&app.pool, "bob@example.com").await;
        let new_email = json!({ "newEmail": "new@example.com" });
        let path = "users/me/email-change-codes";
        let change = post(&app, Some("alice"), path, new_email, "en").await;
        assert_eq!(change.body, json!({ "codeRequired": true }));
        let change_code = newest_code(&app.pool, "new@example.com").await;
        let body = json!({
            "newEmail": "new@example.com", "code": change_code, "srpSalt": "aa",
            "srpVerifier": "bb", "encryptedPrivateKey": "private", "encryptedVaultKeys": [],
            "kdfParams": crate::test_support::current_kdf_params()
        });
        let changed = post(&app, Some("alice"), "users/me/email-changes", body, "en").await;
        assert_eq!(changed.status, StatusCode::OK, "{}", changed.body);

        server.open();
        let mut mails = Vec::new();
        for _ in 0..4 {
            mails.push(server.next().await);
        }
        let mail_to = |to: &str, subject: &str| {
            mails
                .iter()
                .find(|mail| field(mail, "To:") == to && mail.contains(subject))
                .unwrap_or_else(|| panic!("no mail to {to} about {subject} in {mails:#?}"))
        };
        for (to, subject, code) in [
            ("alice@example.com", "Dein Code, um", Some(&recovery_code)),
            (
                "bob@example.com",
                "to open a Bittery share link",
                Some(&share_code),
            ),
            (
                "new@example.com",
                "to confirm your new email",
                Some(&change_code),
            ),
            ("alice@example.com", "email address was changed", None),
        ] {
            let mail = mail_to(to, subject);
            assert_eq!(field(mail, "From:"), "Bittery <bittery@example.com>");
            assert!(field(mail, "Content-Type:").starts_with("text/plain"));
            match code {
                Some(code) => assert!(mail.contains(code.as_str()), "{mail}"),
                None => assert!(!mail.contains("new@example.com"), "{mail}"),
            }
        }
    })
    .await;
}

/// Whoever changed the credentials may not be the person, so the person hears of it.
#[tokio::test]
async fn new_credentials_are_announced_in_the_language_of_the_person() {
    let mut server = MailServer::start(&[], 0).await;
    server.open();
    let settings = sends_through(&server.port, &[PLAIN]);
    with_api_test_app_state("mail_new_credentials", settings, |app| async move {
        seed(&app.pool).await;
        let credentials = json!({
            "srpSalt": "aa", "srpVerifier": "bb", "encryptedPrivateKey": "private",
            "encryptedVaultKeys": [], "kdfParams": crate::test_support::current_kdf_params()
        });
        let mut secret_key = credentials.clone();
        secret_key["secretKeyHint"] = json!("A3-ABCDEF");
        let recovery_key = json!({ "encryptedMasterKey": "sealed", "recoveryKeyHint": "R1-ABCDEF", "recoveryKeyProof": "ab".repeat(32) });
        for (method, path, body, language, subject) in [
            (Method::POST, "password-changes", &credentials, "en", "master password of your Bittery account"),
            (Method::POST, "secret-key-rotations", &secret_key, "de", "einen neuen Secret Key"),
            (Method::PUT, "recovery-key", &recovery_key, "en", "a new Recovery Key"),
        ] {
            let mut headers = authenticated_json_headers(&app.issue_session("alice").await.token);
            headers.insert(ACCEPT_LANGUAGE, HeaderValue::from_static(language));
            let path = format!("/api/v1/users/me/{path}");
            let changed = app.api_json_proved(method, &path, Some(body.clone()), headers).await;
            assert_eq!(changed.status, StatusCode::OK, "{path}: {}", changed.body);
            let mail = server.next().await;
            assert_eq!(field(&mail, "To:"), "alice@example.com");
            assert!(field(&mail, "Subject:").contains(subject), "{mail}");
        }
    })
    .await;
}

#[tokio::test]
async fn recovery_answers_the_same_for_every_address() {
    let mut server = MailServer::start(&[], 0).await;
    server.open();
    let settings = sends_through(
        &server.port,
        &[
            ("SMTP_TLS", "none"),
            ("RATE_LIMIT_RECOVERY_VERIFY_MAX", "3"),
        ],
    );
    with_api_test_app_state("mail_recovery_same", settings, |app| async move {
        seed(&app.pool).await;
        let mut answers = Vec::new();
        for email in ["nobody@example.com", "alice@example.com"] {
            let requested = request_recovery(&app, email).await;
            let mut seen = vec![(requested.status, requested.body)];
            for _ in 0..4 {
                let body = json!({ "email": email, "code": "000000" });
                let path = "auth/recovery-verifications/verify";
                let answer = post(&app, None, path, body, "en").await;
                seen.push((answer.status, answer.body["success"].clone()));
            }
            answers.push(seen);
        }
        assert_eq!(answers[0], answers[1]);
        // Only the address with an Account got a mail.
        assert!(server.next().await.contains("To: alice@example.com"));
        assert!(server.received.try_recv().is_err());
    })
    .await;
}

#[tokio::test]
async fn a_server_without_mail_says_so() {
    let settings = |state| with_test_config(state, &[("BITTERY_ENABLE_DEV_AUTH_STUBS", "false")]);
    with_api_test_app_state("mail_none", settings, |app| async move {
        seed(&app.pool).await;
        let meta = app
            .api_json(Method::GET, "/api/meta", None, HeaderMap::new())
            .await;
        let capabilities = meta.body["capabilities"].as_array().unwrap();
        assert!(!capabilities.contains(&json!("mail")));

        for email in ["alice@example.com", "nobody@example.com"] {
            let begun = request_recovery(&app, email).await;
            assert_eq!(begun.status, StatusCode::ACCEPTED);
            assert_eq!(
                begun.body,
                json!({ "success": true, "codeRequired": false })
            );
        }
        let test = post(&app, Some("alice"), "test-mails", json!({}), "en").await;
        assert_eq!(test.body, json!({ "outcome": "notSetUp" }));
    })
    .await;
}

/// The answer to a test mail and what the mail server heard.
async fn test_mail(
    name: &'static str,
    answers: &'static [(&'static str, &'static str)],
    more: &[(&str, &str)],
) -> (Value, String) {
    let mut server = MailServer::start(answers, 0).await;
    server.open();
    let settings = sends_through(&server.port, more);
    with_api_test_app_state(name, settings, |app| async move {
        seed(&app.pool).await;
        let answer = post(&app, Some("alice"), "test-mails", json!({}), "en").await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        (answer.body["outcome"].clone(), server.next().await)
    })
    .await
}

const PLAIN: (&str, &str) = ("SMTP_TLS", "none");
const USER: (&str, &str) = ("SMTP_USERNAME", "bittery");
const PASSWORD: (&str, &str) = ("SMTP_PASSWORD", "secret");

#[tokio::test]
async fn a_test_mail_says_what_is_wrong() {
    const NO_TLS: &[(&str, &str)] = &[("EHLO", "250 AUTH PLAIN")];
    const WRONG_PASSWORD: &[(&str, &str)] =
        &[("EHLO", "250-hi\r\n250 AUTH PLAIN"), ("AUTH", "535 no")];
    let (sent, no_tls, sign_in, refused) = tokio::join!(
        test_mail("mail_test_sent", &[], &[PLAIN]),
        test_mail("mail_test_tls", NO_TLS, &[USER, PASSWORD]),
        test_mail(
            "mail_test_sign_in",
            WRONG_PASSWORD,
            &[PLAIN, USER, PASSWORD]
        ),
        test_mail("mail_test_refused", &[("MAIL", "550 no")], &[PLAIN]),
    );
    assert_eq!(sent.0, "sent");
    assert_eq!(field(&sent.1, "To:"), "alice@example.com");
    assert_eq!(no_tls.0, "noTls");
    // Without TLS neither the password nor a mail leaves the Server.
    assert!(!no_tls.1.contains("AUTH") && !no_tls.1.contains("MAIL"));
    assert_eq!(sign_in.0, "signInRefused");
    assert_eq!(refused.0, "refused");
}

#[tokio::test]
async fn only_an_admin_of_the_server_sends_test_mails_and_not_without_end() {
    // Nobody listens on this port.
    let settings = sends_through("1", &[PLAIN]);
    with_api_test_app_state("mail_test_admin", settings, |app| async move {
        seed(&app.pool).await;
        seed_user(&app.pool, "carol", "Carol", "carol@example.com").await;
        assign_user_to_team(&app.pool, "carol", "team", "member").await;
        // Dave left the Team and owns a personal one now.
        seed_user(&app.pool, "dave", "Dave", "dave@example.com").await;
        seed_team(&app.pool, "own", "Dave", "dave", "personal").await;
        assign_user_to_team(&app.pool, "dave", "own", "owner").await;
        for user in ["carol", "dave"] {
            let refused = post(&app, Some(user), "test-mails", json!({}), "en").await;
            assert_eq!(refused.status, StatusCode::FORBIDDEN);
        }

        for _ in 0..10 {
            let answer = post(&app, Some("alice"), "test-mails", json!({}), "en").await;
            assert_eq!(answer.body, json!({ "outcome": "unreachable" }));
        }
        let limited = post(&app, Some("alice"), "test-mails", json!({}), "en").await;
        assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    })
    .await;
}
