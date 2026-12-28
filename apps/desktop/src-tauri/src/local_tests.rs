//! Desktop's native parts with the PostgreSQL from the bundle. Each run has its own files and
//! uses the same Core requests as a page. No window and no access to the person's keychain.
use super::*;
use crate::{
    ask_server::PublicClient, keychain::tests::TestStore, runtime_host, tauri_api::AskServerArgs,
};
use bittery_client_core::{
    AccountId, BrowserAction, BrowserAnswer, BrowserPage, ImportItemDraft, ItemDraft,
    ItemsProjection, LoginItemData, ObservationRequest, ObservationSink, OperationResolution,
    PersonProof, PublicItemDraft, RequestCancellation, RuntimeProjection, RuntimeRequest,
    RuntimeResponse, ServerSearch, LOCAL_ORIGIN,
};
use bittery_client_native::NativeRuntime;
use std::{
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

const PASSWORD: &str = "Only in a new temporary profile 782!";
const EMAIL: &str = "alice@example.test";

fn bundled() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/bundle-resources/postgresql/bin")
}

fn server(root: &Path) -> LocalServer {
    LocalServer::new(
        root.join("Local Server"),
        bundled(),
        NativeHttpClient::new().unwrap(),
    )
}

async fn open(server: &LocalServer, path: &Path) -> Arc<NativeRuntime> {
    std::fs::create_dir_all(path).unwrap();
    let key = TestStore::new(path).key().unwrap();
    runtime_host::open_in(path.into(), key, server.client.clone())
        .await
        .unwrap()
}

async fn ask(runtime: &NativeRuntime, request: RuntimeRequest) -> RuntimeResponse {
    runtime
        .core()
        .request(request, RequestCancellation::new())
        .await
        .unwrap()
}

#[derive(Default)]
struct Shown(std::sync::Mutex<Option<RuntimeProjection>>);

impl ObservationSink for Shown {
    fn publish(&self, projection: RuntimeProjection) {
        *self.0.lock().unwrap() = Some(projection);
    }
    fn retract(&self) {}
}

fn look(runtime: &NativeRuntime, request: ObservationRequest) -> RuntimeProjection {
    let sink = Arc::new(Shown::default());
    let _handle = runtime.core().observe(request, sink.clone()).unwrap();
    let shown = sink.0.lock().unwrap().take();
    shown.unwrap()
}

fn items(runtime: &NativeRuntime, id: &AccountId) -> ItemsProjection {
    let RuntimeProjection::Items(items) = look(
        runtime,
        ObservationRequest::Items {
            account_id: id.clone(),
        },
    ) else {
        panic!("no Items")
    };
    items
}

/// The same browser request works for the embedded Server and for an existing address.
async fn browser_fill(device: &NativeRuntime, id: &AccountId) -> bittery_client_core::SecretString {
    let core = device.core();
    let proof = core
        .approve_browser(
            std::slice::from_ref(id),
            PersonProof::MasterPassword(PASSWORD.into()),
        )
        .await
        .unwrap();
    let profile = core.connect_browser(proof).await.unwrap();
    let scope = core.browser_access(&profile).await.unwrap();
    assert_eq!(core.browser_accounts(&scope).len(), 1);
    core.close_desktop_window().await.unwrap();
    let page = BrowserPage {
        tab_id: 7,
        frame_id: 0,
        document_id: "current".into(),
        origin: "https://example.test".into(),
    };
    let act = |action| {
        core.browser_action(
            &scope,
            id.clone(),
            page.clone(),
            action,
            None,
            RequestCancellation::new(),
        )
    };
    let BrowserAnswer::Rows { rows, .. } = act(BrowserAction::Browse {
        query: Some("First".into()),
        vault_id: None,
        include: None,
        category: None,
    })
    .await
    .unwrap() else {
        panic!()
    };
    let first = rows
        .into_iter()
        .find(|row| row.item.title == "First")
        .unwrap();
    let BrowserAnswer::FilledIn { values, .. } = act(BrowserAction::FillFields {
        guard: first.guard,
        shown_origin: page.origin.clone(),
        confirmed_for: None,
        place: None,
        wanted: serde_json::from_str(r#"["password"]"#).unwrap(),
    })
    .await
    .unwrap() else {
        panic!()
    };
    assert_eq!(values.len(), 1);
    assert_eq!(values[0].text, "a test password");
    profile
}

fn login(title: String) -> ItemDraft {
    ItemDraft::Login(LoginItemData {
        title,
        username: Some("Alice".into()),
        password: Some("a test password".into()),
        url: Some("https://example.test".into()),
        ..Default::default()
    })
}

/// Report the native test process and the database separately. A sum of resident sizes counts
/// shared pages more than once. The measurement does not include a WebView.
async fn idle_memory(pid_file: &Path) {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    tokio::time::sleep(Duration::from_secs(3)).await;
    let file = std::fs::read_to_string(pid_file).unwrap();
    let postgres = Pid::from_u32(file.lines().next().unwrap().parse().unwrap());
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().without_tasks().with_memory(),
    );
    let app = system.process(Pid::from_u32(std::process::id())).unwrap();
    let database: u64 = system
        .processes()
        .values()
        .filter(|process| process.pid() == postgres || process.parent() == Some(postgres))
        .map(|process| process.memory())
        .sum();
    println!(
        "Idle resident bytes, Core and Server: {}, PostgreSQL with workers: {database}",
        app.memory()
    );
}

async fn applied(runtime: &NativeRuntime, id: &AccountId, count: usize) {
    tokio::time::timeout(Duration::from_secs(180), async {
        loop {
            let RuntimeProjection::Operations(shown) = look(
                runtime,
                ObservationRequest::Operations {
                    account_id: id.clone(),
                },
            ) else {
                panic!("no Operations")
            };
            assert!(shown
                .operations
                .iter()
                .all(|op| op.resolution != OperationResolution::Rejected));
            if shown
                .operations
                .iter()
                .filter(|op| op.resolution == OperationResolution::Applied)
                .count()
                >= count
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("the Server did not confirm every Operation");
}

async fn registration(local: &LocalServer, address: &str) -> Result<u16, String> {
    let args = AskServerArgs {
        server_url: address.into(),
        insecure_transport_confirmed: false,
        as_stranger: false,
        method: "GET".into(),
        path: "/api/v1/auth/registration-status".into(),
        body: None,
    };
    PublicClient(local.client.clone())
        .ask(args)
        .await
        .map(|response| response.status)
}

#[tokio::test]
async fn a_remote_setup_never_creates_a_server_or_uses_a_bare_local_address() {
    let root = tempfile::tempdir().unwrap();
    let local = server(root.path());
    let device = open(&local, root.path()).await;
    assert!(!local.resume(&device).await.unwrap());
    device.shutdown().await.unwrap();
    assert!(registration(&local, LOCAL_ORIGIN).await.is_err());
    assert!(!local.folder.exists());
    local.stop().await;
    assert!(local.start(&device).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "run after node scripts/prepare-postgres.mjs in apps/desktop"]
async fn local_first_password() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let local = server(root);
    let pid = local.folder.join("postgres/postmaster.pid");
    let started = Instant::now();
    let device = open(&local, root).await;
    assert!(!local.resume(&device).await.unwrap());
    let address = local.start(&device).await.unwrap();
    println!(
        "Desktop Core and Server, first start: {:?}",
        started.elapsed()
    );
    assert!(address.starts_with(&format!("{LOCAL_ORIGIN}/open#")));
    assert!(local.start(&device).await.unwrap() == address);
    assert!(pid.exists());

    assert!(server(root).start(&device).await.is_err(), "two owners");
    assert_ne!(registration(&local, LOCAL_ORIGIN).await.unwrap(), 200);
    assert_eq!(registration(&local, &address).await.unwrap(), 200);
    let found = ask(
        &device,
        RuntimeRequest::FindServer {
            address: address.clone(),
            insecure_transport_confirmed: false,
        },
    )
    .await;
    assert!(matches!(
        found,
        RuntimeResponse::ServerSearched {
            answer: ServerSearch::Found {
                sends_mail: false,
                ..
            }
        }
    ));
    let RuntimeResponse::SignupPrepared { secret_key, .. } =
        ask(&device, RuntimeRequest::PrepareSignup).await
    else {
        panic!("no Emergency Kit")
    };
    let signup = RuntimeRequest::CompleteSignup {
        server_url: address.clone(),
        email: EMAIL.into(),
        name: "Alice".into(),
        master_password: PASSWORD.into(),
        vault_name: "Personal".into(),
        invitation_token: None,
        insecure_transport_confirmed: false,
    };
    let RuntimeResponse::SignupCompleted {
        account_id: Some(id),
    } = ask(&device, signup).await
    else {
        panic!("the Account did not open")
    };
    let vault = items(&device, &id).vaults[0].vault_id.clone();
    let save = |title: &str| RuntimeRequest::CreateItem {
        account_id: id.clone(),
        vault_id: vault.clone(),
        draft: login(title.into()),
    };
    assert!(matches!(
        ask(&device, save("First")).await,
        RuntimeResponse::Accepted { .. }
    ));
    applied(&device, &id, 1).await;
    let profile = browser_fill(&device, &id).await;
    device.core().lock_everything().await.unwrap();
    assert_eq!(
        device
            .core()
            .browser_access(&profile)
            .await
            .unwrap()
            .locked_accounts(),
        std::slice::from_ref(&id)
    );
    assert_eq!(registration(&local, &address).await.unwrap(), 200);
    let unlock = || RuntimeRequest::QuickUnlock {
        account_id: id.clone(),
        master_password: PASSWORD.into(),
    };
    ask(&device, unlock()).await;
    // Quit immediately after the second local commit. Its delivery may still be under way.
    assert!(matches!(
        ask(&device, save("At quit")).await,
        RuntimeResponse::Accepted { .. }
    ));
    device.shutdown().await.unwrap();
    local.stop().await;

    assert!(!pid.exists());
    assert!(registration(&local, &address).await.is_err());
    drop(device);

    let started = Instant::now();
    let second = server(root);
    let device = open(&second, root).await;
    assert!(second.resume(&device).await.unwrap());
    println!(
        "Desktop Core and Server, second start: {:?}",
        started.elapsed()
    );
    assert!(second.start(&device).await.unwrap() == address);
    ask(&device, unlock()).await;
    assert_eq!(items(&device, &id).items.len(), 2);
    applied(&device, &id, 2).await;

    let mut total = 2;
    if std::env::var_os("BITTERY_MEASURE_IMPORT").is_some() {
        idle_memory(&pid).await;
        let start = Instant::now();
        for batch in 0..25 {
            let items = (0..200)
                .map(|row| ImportItemDraft {
                    draft: login(format!("Imported {}", batch * 200 + row)),
                    favorite: false,
                    sealed_passkeys: None,
                })
                .collect();
            let import = RuntimeRequest::ImportItems {
                account_id: id.clone(),
                reservation: None,
                vault_id: vault.clone(),
                items,
            };
            assert!(matches!(
                ask(&device, import).await,
                RuntimeResponse::ImportBatchAccepted { .. }
            ));
        }
        println!("5,000 Logins accepted by Core: {:?}", start.elapsed());
        applied(&device, &id, 27).await;
        println!(
            "5,000 Logins confirmed by the Server: {:?}",
            start.elapsed()
        );
        total += 5000;
    }
    device.shutdown().await.unwrap();

    // A fresh Replica can only get these Items from the Server's database.
    let fresh = open(&second, &root.join("empty")).await;
    let sign_in = |server_url| RuntimeRequest::SignIn {
        server_url,
        email: EMAIL.into(),
        master_password: PASSWORD.into(),
        secret_key: secret_key.to_string(),
        insecure_transport_confirmed: false,
    };
    let RuntimeResponse::SignedIn { account_id, .. } = ask(&fresh, sign_in(address)).await else {
        panic!("could not sign in")
    };
    let shown = items(&fresh, &account_id);
    assert_eq!(shown.items.len(), total);
    for title in ["First", "At quit"] {
        assert!(shown
            .items
            .iter()
            .any(|item| matches!(&item.data, PublicItemDraft::Login(login)
            if login.title == title && login.password.as_deref() == Some("a test password"))));
    }
    fresh.shutdown().await.unwrap();
    second.stop().await;
    assert!(!pid.exists());

    // Serve the test database as a standalone Server. An existing address on a real
    // loopback port must still work in a Desktop profile that never chose local setup.
    let (standalone, address) = ServerRuntime::on_this_computer(second.folder, second.bin)
        .await
        .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let address = address.replacen(LOCAL_ORIGIN, &origin, 1);
    let (stop, closed) = tokio::sync::oneshot::channel();
    let task = tokio::spawn(standalone.serve(listener, async move {
        let _ = closed.await;
    }));
    let profile = root.join("remote");
    let remote = server(&profile);
    let device = open(&remote, &profile).await;
    assert_eq!(registration(&remote, &address).await.unwrap(), 200);
    let RuntimeResponse::SignedIn { account_id, .. } = ask(&device, sign_in(address)).await else {
        panic!("could not sign in to the existing Server")
    };
    assert_eq!(items(&device, &account_id).items.len(), total);
    let profile = browser_fill(&device, &account_id).await;
    device.core().lock_everything().await.unwrap();
    assert_eq!(
        device
            .core()
            .browser_access(&profile)
            .await
            .unwrap()
            .locked_accounts(),
        [account_id]
    );
    assert!(!remote.resume(&device).await.unwrap());
    assert!(!remote.folder.exists());
    device.shutdown().await.unwrap();
    stop.send(()).unwrap();
    task.await.unwrap().unwrap();
    assert!(!pid.exists());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the PostgreSQL prepared for Desktop"]
async fn abandoned_local_setup_stops_and_does_not_resume() {
    let root = tempfile::tempdir().unwrap();
    let local = server(root.path());
    let device = open(&local, root.path()).await;
    local.start(&device).await.unwrap();
    let pid = local.folder.join("postgres/postmaster.pid");
    assert!(pid.exists());
    local.end().await;
    assert!(!pid.exists());
    assert!(!local.resume(&device).await.unwrap());
    assert!(!pid.exists());
    device.shutdown().await.unwrap();
}

async fn new_local_account(
    local: &LocalServer,
    device: &NativeRuntime,
) -> (AccountId, bittery_client_core::SecretString) {
    let address = local.start(device).await.unwrap();
    let RuntimeResponse::SignupPrepared { secret_key, .. } =
        ask(device, RuntimeRequest::PrepareSignup).await
    else {
        panic!("no Emergency Kit")
    };
    let signup = RuntimeRequest::CompleteSignup {
        server_url: address,
        email: EMAIL.into(),
        name: "Alice".into(),
        master_password: PASSWORD.into(),
        vault_name: "Personal".into(),
        invitation_token: None,
        insecure_transport_confirmed: false,
    };
    let RuntimeResponse::SignupCompleted {
        account_id: Some(id),
    } = ask(device, signup).await
    else {
        panic!("no local Account")
    };
    (id, secret_key)
}

fn publication(id: &AccountId, url: &str) -> crate::tauri_api::SetOutsideLinksArgs {
    crate::tauri_api::SetOutsideLinksArgs {
        account_id: id.as_str().into(),
        master_password: Some(PASSWORD.into()),
        url: Some(url.into()),
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the PostgreSQL and recipient page prepared for Desktop"]
async fn recipient_publication_requires_the_person_at_an_unlocked_local_account() {
    use crate::share_links::change;
    let root = tempfile::tempdir().unwrap();
    let local = server(root.path());
    let device = open(&local, root.path()).await;
    let (id, _) = new_local_account(&local, &device).await;
    let approved = "https://share.example.test:57253";
    let next = "https://elsewhere.example";
    let links = local.share_links().await.unwrap();
    change(&local, &device, publication(&id, approved))
        .await
        .unwrap();
    check_packaged_link(&device, &id).await;
    device.core().lock_everything().await.unwrap();
    let locked = change(&local, &device, publication(&id, next)).await;
    let status = links.status().await.unwrap();
    device.shutdown().await.unwrap();
    drop(device);
    local.end().await;
    assert!(locked.is_err());
    assert_eq!(status, (Some(approved.into()), true));
    let device = open(&local, root.path()).await;
    assert!(local.resume(&device).await.unwrap());
    let links = local.share_links().await.unwrap();
    assert_eq!(links.status().await.unwrap(), (Some(approved.into()), true));
    ask(
        &device,
        RuntimeRequest::QuickUnlock {
            account_id: id.clone(),
            master_password: PASSWORD.into(),
        },
    )
    .await;
    assert!(change(
        &local,
        &device,
        publication(&"different-account".into(), next)
    )
    .await
    .is_err());
    let mut missing = publication(&id, next);
    missing.master_password = None;
    assert!(change(&local, &device, missing).await.is_err());
    let mut wrong = publication(&id, next);
    wrong.master_password = Some("incorrect".into());
    assert!(change(&local, &device, wrong).await.is_err());
    assert_eq!(links.status().await.unwrap(), (Some(approved.into()), true));
    ask(&device, RuntimeRequest::RemoveAccount { account_id: id }).await;
    assert_eq!(links.status().await.unwrap(), (None, false));
    local.end().await;
    assert!(!local.resume(&device).await.unwrap());
    local.start(&device).await.unwrap();
    let (_, listening) = local.share_links().await.unwrap().status().await.unwrap();
    device.shutdown().await.unwrap();
    local.stop().await;
    assert!(!listening);
}

/// Create the link through Desktop's Core. With BITTERY_TEST_RECIPIENT_BROWSER=1
/// the same packaged resources also have to open it in a fresh Firefox profile.
async fn check_packaged_link(device: &NativeRuntime, id: &AccountId) {
    use bittery_client_core::{
        server_contract::ShareLinkAccessMode, CreateShareDraft, ShareExpiration,
    };
    use tokio::{io::AsyncWriteExt, process::Command};
    let vault_id = items(device, id).vaults[0].vault_id.clone();
    ask(
        device,
        RuntimeRequest::CreateItem {
            account_id: id.clone(),
            vault_id,
            draft: login("Synthetic login".into()),
        },
    )
    .await;
    applied(device, id, 1).await;
    let item_id = items(device, id).items[0].item_id.clone();
    let share = RuntimeRequest::CreateShare {
        account_id: id.clone(),
        item_id,
        draft: CreateShareDraft {
            access_mode: ShareLinkAccessMode::Anyone,
            expires_in: ShareExpiration::OneDay,
            is_one_time_use: true,
            allowed_email: None,
            show_sender_name: false,
            include_one_time_secret: false,
        },
    };
    let RuntimeResponse::ShareLinkCreated { link, .. } = ask(device, share).await else {
        panic!("no link")
    };
    assert!(link
        .share_url
        .starts_with("https://share.example.test:57253/share/"));
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    for file in [
        "recipient.js",
        "recipient.css",
        "index_bg.wasm",
        "InterVariable.woff2",
        "GeistMono-Latin.woff2",
        "GeistMono-LatinExt.woff2",
    ] {
        let response = client
            .get(format!("http://127.0.0.1:57252/recipient/{file}"))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        assert!(response.content_length().unwrap() > 0);
    }
    if std::env::var("BITTERY_TEST_RECIPIENT_BROWSER").as_deref() == Ok("1") {
        let web = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web");
        let mut browser = Command::new("node")
            .current_dir(web)
            .args(["scripts/recipient-browser.mjs", "57252"])
            .stdin(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        browser
            .stdin
            .take()
            .unwrap()
            .write_all(link.share_url.as_bytes())
            .await
            .unwrap();
        assert!(browser.wait().await.unwrap().success());
    }
}

async fn add_back(local: &LocalServer, device: &NativeRuntime, secret_key: &str) -> AccountId {
    let sign_in = RuntimeRequest::SignIn {
        server_url: local.start(device).await.unwrap(),
        email: EMAIL.into(),
        master_password: PASSWORD.into(),
        secret_key: secret_key.into(),
        insecure_transport_confirmed: false,
    };
    let RuntimeResponse::SignedIn { account_id, .. } = ask(device, sign_in).await else {
        panic!("could not sign in again")
    };
    account_id
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the PostgreSQL and recipient page prepared for Desktop"]
async fn recipient_wipe_closes_publication_and_subsequent_setup_starts_private() {
    let root = tempfile::tempdir().unwrap();
    let local = server(root.path());
    let device = open(&local, root.path()).await;
    let (id, key) = new_local_account(&local, &device).await;
    let links = local.share_links().await.unwrap();
    let address = "https://approved.example";
    crate::share_links::change(&local, &device, publication(&id, address))
        .await
        .unwrap();
    assert!(matches!(
        ask(&device, RuntimeRequest::Wipe).await,
        RuntimeResponse::Teardown {
            status: bittery_client_core::TeardownStatus::Complete,
            ..
        }
    ));
    let after_wipe = links.status().await.unwrap();
    let socket_closed = tokio::net::TcpStream::connect("127.0.0.1:57252")
        .await
        .is_err();
    let new_id = add_back(&local, &device, &key).await;
    let after_setup = links.status().await.unwrap();
    // A replacement Account can approve the address again, and is covered by the same withdrawal rule.
    crate::share_links::change(&local, &device, publication(&new_id, address))
        .await
        .unwrap();
    ask(
        &device,
        RuntimeRequest::RemoveAccount { account_id: new_id },
    )
    .await;
    let after_second = links.status().await.unwrap();
    device.shutdown().await.unwrap();
    local.stop().await;
    assert_eq!(after_wipe, (None, false));
    assert!(socket_closed);
    assert_eq!(after_setup, (None, false));
    assert_eq!(after_second, (None, false));
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the PostgreSQL and recipient page prepared for Desktop"]
async fn recipient_failed_withdrawal_cannot_republish_after_sign_in_and_restart() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let root = tempfile::tempdir().unwrap();
    let local = server(root.path());
    let device = open(&local, root.path()).await;
    let (id, key) = new_local_account(&local, &device).await;
    let links = local.share_links().await.unwrap();
    crate::share_links::change(
        &local,
        &device,
        publication(&id, "https://approved.example"),
    )
    .await
    .unwrap();
    // Only the Server folder is read-only. Core can still remove the Account.
    fs::set_permissions(&local.folder, fs::Permissions::from_mode(0o500)).unwrap();
    let response = ask(
        &device,
        RuntimeRequest::RemoveAccount {
            account_id: id.clone(),
        },
    )
    .await;
    assert_eq!(links.status().await.unwrap(), (None, false));
    assert!(matches!(
        response,
        RuntimeResponse::Teardown {
            status: bittery_client_core::TeardownStatus::Complete,
            ..
        }
    ));
    // Keep unlink unavailable until the new installation is complete.
    let replacement = add_back(&local, &device, &key).await;
    fs::set_permissions(&local.folder, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(replacement != id);
    let same_process = links.status().await.unwrap();
    device.shutdown().await.unwrap();
    local.stop().await;
    drop(device);
    let second = server(root.path());
    let device = open(&second, root.path()).await;
    assert!(second.resume(&device).await.unwrap());
    let resumed = second.share_links().await.unwrap().status().await.unwrap();
    device.shutdown().await.unwrap();
    second.stop().await;
    assert_eq!(resumed, (None, false));
    assert_eq!(same_process, (None, false));
}
