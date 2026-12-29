//! What the secret part of the address of a Server changes, and what it does not. The fake Server asks
//! for it with every request, so all the other tests show that it is always there.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::server_address::{picture_key, DoorSecret};

const VAULT: &str = "vault-home";
const NEW_DOOR: &str = "wwww-xxxx-yyyy-zzzz-2345";

async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(VAULT, Holds::AsOwner);
    server.add_item(VAULT, "bank", &login("Bank"));
    TestRuntime::start(&server).await
}

/// The address on a new Emergency Kit.
async fn passed_on(device: &TestRuntime) -> Result<String, RuntimeError> {
    let new_key = RuntimeRequest::PrepareAccountKey {
        account_id: account(),
        current_master_password: PASSWORD.into(),
        kind: crate::AccountKeyKind::RecoveryKey,
    };
    match device.request(new_key).await? {
        RuntimeResponse::AccountKeyPrepared { kit, .. } => Ok(kit.server_url),
        other => panic!("expected a kit, got {other:?}"),
    }
}

fn sign_in_with(door: &str) -> RuntimeRequest {
    let RuntimeRequest::SignIn {
        email,
        master_password,
        secret_key,
        ..
    } = full_sign_in(PASSWORD)
    else {
        unreachable!("it is a sign-in")
    };
    RuntimeRequest::SignIn {
        server_url: format!("{HOME_SERVER}/open#{door}"),
        email,
        master_password,
        secret_key,
        insecure_transport_confirmed: false,
    }
}

async fn stored_secret(device: &TestRuntime) -> Option<String> {
    let account_id = account();
    let state = device.runtime.require_snapshot(&account_id).unwrap();
    let storage = &device.runtime.platform_storage;
    let metadata = storage.load_account_metadata(&account_id, &state.incarnation);
    let metadata = metadata.await.unwrap().unwrap();
    assert_eq!(metadata.normalized_server_url, HOME_SERVER);
    metadata.door.map(|door| door.shown())
}

#[tokio::test]
async fn a_new_secret_leaves_the_account_its_keys_and_its_changes_as_they_were() {
    let device = device().await;
    let before = device.runtime.require_snapshot(&account()).unwrap();
    device.server.state().door = NEW_DOOR.into();
    device.accept(device.edit("bank", "Not sent yet")).await;
    device.advance(60_000).await;

    // The Account stays open, and nothing of it is given up or refused.
    let status = device.status();
    assert_eq!(status.access, AccountAccessState::Unlocked);
    assert_eq!(
        status.waiting_reason,
        Some(AccountWaitingReason::ServerClosed)
    );
    assert_eq!((status.unsent_changes, status.unsaved_changes), (1, 0));

    // Whoever has only the old address cannot make this Device forget the one that worked.
    let refused = device
        .request(sign_in_with("aaaa-aaaa-aaaa-aaaa-aaaa"))
        .await;
    assert_eq!(refused.unwrap_err().code, RuntimeErrorCode::ServerClosed);
    assert_eq!(stored_secret(&device).await.as_deref(), Some(DOOR));

    device.request(sign_in_with(NEW_DOOR)).await.unwrap();
    device.deliver().await;
    assert_eq!(stored_secret(&device).await.as_deref(), Some(NEW_DOOR));
    let status = device.status();
    assert_eq!((status.waiting_reason, status.unsent_changes), (None, 0));
    let after = device.runtime.require_snapshot(&account()).unwrap();
    assert_eq!(
        (&after.account_id, &after.user_id),
        (&before.account_id, &before.user_id)
    );
    assert!(after.trusted_keys().eq(before.trusted_keys()));
    assert_eq!(device.titles()[0].0, "Not sent yet");
    assert_eq!(
        device.runtime.replica.snapshots().len(),
        1,
        "it is no second Account"
    );
}

/// The Server cannot say whether the password is right, so it is the same as no connection.
#[tokio::test]
async fn a_locked_account_still_opens_with_what_is_here() {
    let device = device().await;
    device.lock().await;
    device.server.state().door = NEW_DOOR.into();
    device.enter_password(PASSWORD).await.unwrap();
    assert_eq!(device.titles()[0].0, "Bank");
    device.settle().await;
    let reason = device.status().waiting_reason;
    assert_eq!(reason, Some(AccountWaitingReason::ServerClosed));
}

#[tokio::test]
async fn only_what_somebody_passes_on_shows_the_secret() {
    let device = device().await;
    let status = device.status();
    let shown = status.display_identity.clone().unwrap();
    assert_eq!(shown.server_url, HOME_SERVER);
    let key = picture_key(DoorSecret::parse(DOOR).as_ref());
    assert_eq!(shown.picture_key, key);
    assert!(!format!("{status:?}").contains(DOOR));
    let request = sign_in_with(DOOR);
    assert!(!format!("{request:?}").contains(DOOR));

    let whole = format!("{HOME_SERVER}/open#{DOOR}");
    assert_eq!(passed_on(&device).await.unwrap(), whole);
}

/// The secret comes from the Server, and the place is where this Device has reached it.
#[tokio::test]
async fn a_browser_passes_on_the_address_that_it_uses_itself() {
    let device = device().await;
    let state = device.runtime.require_snapshot(&account()).unwrap();
    let storage = &device.runtime.platform_storage;
    let metadata = storage.load_account_metadata(&state.account_id, &state.incarnation);
    let mut metadata = metadata.await.unwrap().unwrap();
    metadata.door = None;
    storage.store_account_metadata(&metadata).await.unwrap();
    device.server.state().has_cookie = true;

    let whole = format!("{HOME_SERVER}/open#{DOOR}");
    assert_eq!(passed_on(&device).await.unwrap(), whole);

    let official = RuntimeRequest::ReadServerAddress {
        account_id: account(),
    };
    let RuntimeResponse::ServerAddress { address, .. } = device.request(official).await.unwrap()
    else {
        panic!("expected the address of the Server")
    };
    assert_eq!(
        &*address,
        format!("https://official.example.test/open#{DOOR}")
    );
}

#[tokio::test]
async fn a_host_gets_the_address_of_a_picture_that_opens() {
    let device = device().await;
    let key = picture_key(DoorSecret::parse(DOOR).as_ref()).unwrap();
    let sign = format!("{HOME_SERVER}/favicon/example.com");
    let opened = device.runtime.server_picture(sign.clone()).unwrap().0;
    assert_eq!(opened, format!("{sign}?k={key}"));
    assert_eq!(
        device.runtime.server_picture(opened.clone()),
        Some((opened, None))
    );
    for foreign in [
        "https://vault.example.test/cdn/../api/meta",
        "https://vault.example.test/api/meta",
        "https://example.com/favicon/a",
        "https://vault.example.test.evil/cdn/a/b/c",
    ] {
        assert!(device.runtime.server_picture(foreign.into()).is_none());
    }
}

#[tokio::test]
async fn a_scanned_key_covers_discovery_sign_in_and_restarts_until_a_new_scan_and_sign_in() {
    let device = device().await;
    let fragment = format!("{DOOR}?pin={}", "ab".repeat(32));
    let link = format!("{HOME_SERVER}/open#{fragment}");
    let scan = RuntimeRequest::ReadServerCode {
        text: link.clone().into(),
    };
    let RuntimeResponse::ServerCodeRead {
        address: Some(address),
    } = device.request(scan).await.unwrap()
    else {
        panic!("no address")
    };
    assert_eq!(&*address, link);
    device.server.state().tls_key = Some([0xab; 32]);
    let find = |address: &str| RuntimeRequest::FindServer {
        address: address.into(),
        insecure_transport_confirmed: false,
    };
    let found = device.request(find(&address)).await.unwrap();
    assert!(
        matches!(found, RuntimeResponse::ServerSearched { answer: crate::protocol::ServerSearch::Found {server_url, ..} } if server_url == link)
    );
    device.request(sign_in_with(&fragment)).await.unwrap();
    device.lock().await;
    let device = device.crash_and_restart().await;
    assert_eq!(device.runtime.known_address(HOME_SERVER), link);
    assert_eq!(
        device
            .runtime
            .known_address(&format!("{HOME_SERVER}/open#{DOOR}")),
        link
    );
    for other in [
        "https://vault.example.test:8443",
        "https://vault.example.test.evil",
        "http://vault.example.test",
    ] {
        assert_eq!(device.runtime.known_address(other), other);
    }
    let (_, pin) = device
        .runtime
        .server_picture(format!("{HOME_SERVER}/cdn/vaults/one/sign.png"))
        .unwrap();
    assert_eq!(pin, Some([0xab; 32]));
    let alternate = format!("{HOME_SERVER}/different/open#{DOOR}");
    assert_eq!(
        device.runtime.setup_address(&alternate).unwrap_err().code,
        RuntimeErrorCode::ServerKeyMismatch
    );
    device.enter_password(PASSWORD).await.unwrap();
    device.observe(ObservationRequest::Items {
        account_id: account(),
    });
    device.settle().await;
    assert_eq!(passed_on(&device).await.unwrap(), link);

    device.server.state().tls_key = Some([0xcd; 32]);
    device.accept(device.edit("bank", "Waiting")).await;
    device.advance(60_000).await;
    assert_eq!(
        device.status().waiting_reason,
        Some(AccountWaitingReason::ServerKeyMismatch)
    );
    assert_eq!(device.status().unsent_changes, 1);
    for request in [find(&link), sign_in_with(DOOR)] {
        assert_eq!(
            device.request(request).await.unwrap_err().code,
            RuntimeErrorCode::ServerKeyMismatch
        );
    }
    let next = format!("{DOOR}?pin={}", "cd".repeat(32));
    let replacement = format!("{HOME_SERVER}/open#{next}");
    let calls = device.server.calls();
    let confirm = |address: &str| RuntimeRequest::ConfirmServerKey {
        address: address.into(),
    };
    assert!(matches!(
        device.request(confirm(&replacement)).await.unwrap(),
        RuntimeResponse::ServerSearched {
            answer: crate::protocol::ServerSearch::NoBittery
        }
    ));
    assert!(matches!(
        device.request(find(&replacement)).await.unwrap(),
        RuntimeResponse::ServerSearched {
            answer: crate::protocol::ServerSearch::KeyChanged
        }
    ));
    assert!(matches!(
        device
            .request(confirm(&replacement.replace("cdcd", "eeee")))
            .await
            .unwrap(),
        RuntimeResponse::ServerSearched {
            answer: crate::protocol::ServerSearch::NoBittery
        }
    ));
    assert!(matches!(
        device.request(find(&replacement)).await.unwrap(),
        RuntimeResponse::ServerSearched {
            answer: crate::protocol::ServerSearch::KeyChanged
        }
    ));
    assert_eq!(
        device.request(sign_in_with(&next)).await.unwrap_err().code,
        RuntimeErrorCode::ServerKeyMismatch
    );
    assert_eq!(
        device.server.calls(),
        calls,
        "a scan alone never contacts the replacement"
    );
    // If the operator has not switched over yet, the same confirmed code can be retried.
    device.server.state().tls_key = Some([0xab; 32]);
    assert_eq!(
        device
            .request(confirm(&replacement))
            .await
            .unwrap_err()
            .code,
        RuntimeErrorCode::ServerKeyMismatch
    );
    assert_eq!(device.runtime.known_address(HOME_SERVER), link);
    device.server.state().tls_key = Some([0xcd; 32]);
    let pair = confirm(&replacement);
    assert!(matches!(
        device.request(pair).await.unwrap(),
        RuntimeResponse::ServerSearched {
            answer: crate::protocol::ServerSearch::Found { .. }
        }
    ));
    assert_eq!(device.runtime.known_address(HOME_SERVER), link);
    device.request(sign_in_with(&next)).await.unwrap();
    device.deliver().await;
    assert_eq!(device.status().waiting_reason, None);
    assert_eq!(device.status().unsent_changes, 0);
    assert_eq!(
        device.runtime.known_address(HOME_SERVER),
        format!("{HOME_SERVER}/open#{next}")
    );
}

#[tokio::test]
async fn the_browser_uses_a_paired_account_without_receiving_its_address_or_opening_a_session() {
    let device = device().await;
    device.server.state().tls_key = Some([0xab; 32]);
    let fragment = format!("{DOOR}?pin={}", "ab".repeat(32));
    device.request(sign_in_with(&fragment)).await.unwrap();
    device.server.state().offline = true;
    let calls = device.server.calls();

    let core = &device.runtime;
    let proof = PersonProof::MasterPassword(PASSWORD.into());
    let grant = core.approve_browser(&[account()], proof).await.unwrap();
    let profile = core.connect_browser(grant).await.unwrap();
    core.close_desktop_window().await.unwrap();
    let access = core.browser_access(&profile).await.unwrap();
    let shown = core.browser_accounts(&access);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].account_id, account());
    let wire = serde_json::to_string(&shown).unwrap();
    assert!(!wire.contains(HOME_SERVER));
    assert!(!wire.contains(DOOR));
    assert!(!wire.contains(&"ab".repeat(32)));
    assert_eq!(device.server.calls(), calls);
}

#[tokio::test]
async fn broken_pins_and_pins_over_http_never_reach_the_server() {
    let device = device().await;
    let pin = "12".repeat(32);
    for address in [
        format!("{HOME_SERVER}/open#{DOOR}?pin="),
        format!("{HOME_SERVER}/open#{DOOR}?pin={pin}&pin={pin}"),
        format!("{HOME_SERVER}/open#{DOOR}?pin={pin}/token"),
        format!("{HOME_SERVER}/open#{DOOR}?pin={}", "gg".repeat(32)),
        format!("http://vault.example.test/open#{DOOR}?pin={pin}"),
        format!("{HOME_SERVER}/open#bad?pin={pin}"),
    ] {
        let response = device
            .request(RuntimeRequest::ReadServerCode {
                text: address.clone().into(),
            })
            .await
            .unwrap();
        assert!(matches!(
            response,
            RuntimeResponse::ServerCodeRead { address: None }
        ));
        let response = device
            .request(RuntimeRequest::FindServer {
                address,
                insecure_transport_confirmed: true,
            })
            .await
            .unwrap();
        assert!(matches!(
            response,
            RuntimeResponse::ServerSearched {
                answer: crate::protocol::ServerSearch::NoBittery
            }
        ));
    }
}

#[tokio::test]
async fn each_account_uses_its_own_pin_while_the_other_is_still_on_the_old_key() {
    let server = TestServer::new();
    server.add_vault(VAULT, Holds::AsOwner);
    server.add_item(VAULT, "bank", &login("Bank"));
    let device = TestRuntime::start_with_two_accounts(&server, &TestServer::new()).await;
    // Simulate the disk after one of two Accounts on this origin has paired again.
    for (id, key) in [(account(), 0xcd), (other_account(), 0xab)] {
        let state = device.runtime.require_snapshot(&id).unwrap();
        let storage = &device.runtime.platform_storage;
        let mut metadata = storage
            .load_account_metadata(&id, &state.incarnation)
            .await
            .unwrap()
            .unwrap();
        metadata.normalized_server_url = HOME_SERVER.into();
        metadata.door = DoorSecret::parse(DOOR);
        metadata.door.as_mut().unwrap().pin = Some([key; 32]);
        storage.store_account_metadata(&metadata).await.unwrap();
    }
    server.state().tls_key = Some([0xcd; 32]);
    let device = device.crash_and_restart().await;
    assert_eq!(
        device.runtime.setup_address(HOME_SERVER).unwrap_err().code,
        RuntimeErrorCode::ServerKeyMismatch
    );
    assert!(device
        .runtime
        .server_picture(format!("{HOME_SERVER}/favicon/example.com"))
        .is_none());
    device.enter_password(PASSWORD).await.unwrap();
    device.observe(ObservationRequest::Items {
        account_id: account(),
    });
    device.settle().await;
    assert_eq!(
        passed_on(&device).await.unwrap(),
        format!("{HOME_SERVER}/open#{DOOR}?pin={}", "cd".repeat(32))
    );
    device.accept(device.edit("bank", "Changed")).await;
    device.deliver().await;
    assert_eq!(device.status().unsent_changes, 0);
}

#[tokio::test]
async fn recovery_keeps_only_the_confirmed_replacement_until_lock() {
    let device = device().await;
    device.server.state().tls_key = Some([0xab; 32]);
    device
        .request(sign_in_with(&format!("{DOOR}?pin={}", "ab".repeat(32))))
        .await
        .unwrap();
    device.server.state().tls_key = Some([0xcd; 32]);
    let address = format!("{HOME_SERVER}/open#{DOOR}?pin={}", "cd".repeat(32));
    let found = device
        .request(RuntimeRequest::FindServer {
            address: address.clone(),
            insecure_transport_confirmed: false,
        })
        .await
        .unwrap();
    assert!(matches!(
        found,
        RuntimeResponse::ServerSearched {
            answer: crate::protocol::ServerSearch::KeyChanged
        }
    ));
    let confirmed = device
        .request(RuntimeRequest::ConfirmServerKey {
            address: address.clone().into(),
        })
        .await
        .unwrap();
    assert!(matches!(
        confirmed,
        RuntimeResponse::ServerSearched {
            answer: crate::protocol::ServerSearch::Found { .. }
        }
    ));
    device.server.state().strange = Some((
        "recovery-verifications".into(),
        completed(
            202,
            &serde_json::json!({"success": true, "codeRequired": true}),
        ),
    ));
    let begin = || RuntimeRequest::SendRecoveryCode {
        server_url: address.clone(),
        email: "user-1@example.com".into(),
        insecure_transport_confirmed: false,
    };
    for _ in 0..2 {
        assert!(matches!(
            device.request(begin()).await.unwrap(),
            RuntimeResponse::RecoveryBegun {
                code_required: true
            }
        ));
    }
    assert_eq!(
        device
            .runtime
            .setup_address(&address.replace(DOOR, NEW_DOOR))
            .unwrap_err()
            .code,
        RuntimeErrorCode::ServerKeyMismatch
    );
    device.lock().await;
    assert_eq!(
        device.request(begin()).await.unwrap_err().code,
        RuntimeErrorCode::ServerKeyMismatch
    );
}

#[tokio::test]
async fn additional_routes_need_both_native_tls_and_a_pairing() {
    let web = device().await;
    web.server.state().tls_key = Some([0xab; 32]);
    web.request(sign_in_with(&format!("{DOOR}?pin={}", "ab".repeat(32))))
        .await
        .unwrap();
    let phone = TestRuntime::on_a_phone(&TestServer::new()).await;
    for device in [web, phone] {
        device.settle().await;
        let calls = device.server.calls();
        let routes = device
            .request(RuntimeRequest::ReadServerRoutes {
                account_id: account(),
            })
            .await
            .unwrap();
        assert!(matches!(
            routes,
            RuntimeResponse::ServerRoutes { origins: None }
        ));
        let add = RuntimeRequest::ChangeServerRoute {
            account_id: account(),
            address: "https://127.0.0.1:48220".into(),
            remove: false,
        };
        assert!(device.request(add).await.is_err());
        assert_eq!(device.server.calls(), calls);
    }
}

#[tokio::test]
async fn a_reassigned_address_does_not_lock_a_phone_out_of_its_pending_work() {
    let server = TestServer::new();
    server.add_vault(VAULT, Holds::AsOwner);
    server.add_item(VAULT, "bank", &login("Bank"));
    let phone = TestRuntime::on_a_phone(&server).await;
    server.state().desktop = true;
    server.state().tls_key = Some([0xab; 32]);
    phone
        .request(sign_in_with(&format!("{DOOR}?pin={}", "ab".repeat(32))))
        .await
        .unwrap();
    phone.settle().await;
    server.state().offline = true;
    phone.accept(phone.edit("bank", "Waiting")).await;
    phone.settle().await;
    phone.lock().await;
    server.state().offline = false;
    server.state().tls_key = Some([0xcd; 32]);
    assert!(phone
        .enter_password("not the local password")
        .await
        .is_err());
    tokio::time::timeout(
        std::time::Duration::from_secs(3),
        phone.enter_password(PASSWORD),
    )
    .await
    .expect("local unlock waited for repair")
    .unwrap();
    phone.settle().await;
    assert_eq!(phone.status().unsent_changes, 1);
    assert_eq!(
        phone.status().waiting_reason,
        Some(AccountWaitingReason::ServerKeyMismatch)
    );
    phone.lock().await;
    server.state().offline = true;
    server.state().tls_key = None;
    phone.enter_password(PASSWORD).await.unwrap();
    phone.settle().await;
    assert_eq!(phone.status().access, AccountAccessState::Unlocked);
    assert_eq!(
        phone.status().waiting_reason,
        Some(AccountWaitingReason::ServerKeyMismatch),
        "offline unlock must not clear the warning"
    );
    assert!(matches!(
        phone
            .request(RuntimeRequest::ReadServerRoutes {
                account_id: account()
            })
            .await
            .unwrap(),
        RuntimeResponse::ServerRoutes { origins: Some(_) }
    ));
}

#[tokio::test]
async fn accounts_on_the_same_pinned_server_keep_separate_routes_and_file_trust() {
    let a = TestServer::new();
    let b = TestServer::new();
    let device = TestRuntime::start_with_two_accounts(&a, &b).await;
    let runtime = &device.runtime;
    let mut accounts = vec![];
    for (id, route) in [
        (account(), "https://one.test"),
        (other_account(), "https://two.test"),
    ] {
        let state = runtime.require_snapshot(&id).unwrap();
        let mut metadata = runtime
            .platform_storage
            .load_account_metadata(&id, &state.incarnation)
            .await
            .unwrap()
            .unwrap();
        metadata.normalized_server_url = HOME_SERVER.into();
        let mut door = DoorSecret::parse(DOOR).unwrap();
        door.pin = Some([0xab; 32]);
        metadata.door = Some(door);
        metadata.routes = vec![route.into()];
        runtime.access().account(&id).describe(&metadata);
        accounts.push(metadata);
    }
    for metadata in &accounts {
        let client = runtime.account_http(metadata).unwrap();
        let url = url::Url::parse(&format!("{HOME_SERVER}/api/test")).unwrap();
        let routes = client.routes.candidates(&url);
        assert_eq!(routes[1].origin().ascii_serialization(), metadata.routes[0]);
        client.routes.answered(&url, &routes[1]);
        let signed = "/files/document?ends=123&signature=fixture";
        assert_eq!(
            client
                .file_address(format!("{HOME_SERVER}{signed}"))
                .unwrap(),
            format!("{}{signed}", metadata.routes[0])
        );
        let separate = format!("https://objects.test{signed}");
        assert_eq!(client.file_address(separate.clone()).unwrap(), separate);
        for method in ["upload", "download"] {
            let grant = format!(
                "{}/{method}?signature=fixture",
                routes[1].origin().ascii_serialization()
            );
            assert_eq!(client.pin_for_file(&grant), Some([0xab; 32]));
        }
        let mut removed = metadata.clone();
        removed.routes.clear();
        runtime
            .access()
            .account(&removed.account_id)
            .describe(&removed);
        assert!(client.routes.candidates(&url).is_empty());
        let fresh = runtime.account_http(&removed).unwrap();
        assert_eq!(fresh.routes.candidates(&url), [url]);
    }
}

#[tokio::test]
async fn a_discovered_ip_pins_signed_files_and_stores_only_stable_team_and_vault_pictures() {
    let device = device().await;
    let runtime = &device.runtime;
    let state = runtime.require_snapshot(&account()).unwrap();
    let mut metadata = runtime
        .platform_storage
        .load_account_metadata(&account(), &state.incarnation)
        .await
        .unwrap()
        .unwrap();
    metadata.normalized_server_url = "https://192.168.0.4:48220".into();
    metadata.uses_desktop_server = Some(true);
    metadata.door.as_mut().unwrap().pin = Some([0xab; 32]);
    runtime.access().account(&account()).describe(&metadata);
    let http = runtime.account_http(&metadata).unwrap();
    let original = url::Url::parse(&metadata.normalized_server_url).unwrap();
    let new = url::Url::parse("https://192.168.0.5:48220").unwrap();
    assert!(http.routes.discover(&original));
    assert!(!http
        .routes
        .discover(&url::Url::parse("https://100.64.0.4:48220").unwrap()));
    assert!(!http
        .routes
        .discover(&url::Url::parse("https://vault.example.test").unwrap()));
    http.routes.answered(&original, &new);
    assert_eq!(http.routes.candidates(&original)[0], new);
    for kind in ["vaults", "teams"] {
        let mut address = Some(format!("{new}cdn/{kind}/one/icon"));
        http.stable_picture(&mut address);
        assert_eq!(address.unwrap(), format!("{original}cdn/{kind}/one/icon"));
    }
    assert_eq!(
        http.pin_for_file(&format!("{new}files/one")),
        Some([0xab; 32])
    );
}

#[tokio::test]
async fn a_verified_move_updates_the_paired_phones_server_capabilities() {
    let server = TestServer::new();
    let phone = TestRuntime::on_a_phone(&server).await;
    server.state().desktop = true;
    server.state().tls_key = Some([0xab; 32]);
    phone
        .request(sign_in_with(&format!("{DOOR}?pin={}", "ab".repeat(32))))
        .await
        .unwrap();
    phone.settle().await;
    let desktop = || phone.status().display_identity.unwrap().uses_desktop_server;
    assert_eq!(desktop(), Some(true));
    let verify = || RuntimeRequest::ChangeServerRoute {
        account_id: account(),
        address: SAVED_ROUTE.into(),
        remove: false,
    };
    server.state().desktop = false;
    server.state().tls_key = Some([0xcd; 32]);
    assert!(phone.request(verify()).await.is_err());
    assert_eq!(desktop(), Some(true));
    server.state().tls_key = Some([0xab; 32]);
    phone.request(verify()).await.unwrap();
    assert_eq!(desktop(), None);
    server.state().desktop = true;
    phone.request(verify()).await.unwrap();
    assert_eq!(desktop(), Some(true));
}

#[tokio::test]
async fn a_locked_phone_can_resume_after_the_genuine_desktop_returns() {
    resume_paired(true).await;
}

#[tokio::test]
async fn a_locked_phone_can_resume_after_the_paired_container_returns() {
    resume_paired(false).await;
}

async fn resume_paired(desktop: bool) {
    let server = TestServer::new();
    server.add_vault(VAULT, Holds::AsOwner);
    server.add_item(VAULT, "bank", &login("Bank"));
    let phone = TestRuntime::on_a_phone(&server).await;
    server.state().desktop = desktop;
    server.state().tls_key = Some([0xab; 32]);
    phone
        .request(sign_in_with(&format!("{DOOR}?pin={}", "ab".repeat(32))))
        .await
        .unwrap();
    phone.settle().await;
    assert_eq!(
        phone.status().display_identity.unwrap().uses_desktop_server,
        desktop.then_some(true)
    );
    server.state().tls_key = Some([0xcd; 32]);
    phone.accept(phone.edit("bank", "Waiting")).await;
    phone.advance(60_000).await;
    phone.lock().await;
    assert_eq!(
        phone.status().waiting_reason,
        Some(AccountWaitingReason::ServerKeyMismatch)
    );
    assert_eq!(phone.status().unsent_changes, 1);
    let probes = server.state().bare_probes;
    server.state().tls_key = Some([0xab; 32]);
    phone
        .request(RuntimeRequest::NetworkReturned)
        .await
        .unwrap();
    phone.settle().await;
    assert!(
        server.state().bare_probes > probes,
        "expected an anonymous pinned check"
    );
    assert_eq!(phone.status().waiting_reason, None);
    assert_eq!(phone.status().unsent_changes, 0);
    assert_eq!(phone.status().access, AccountAccessState::Locked);
    assert_eq!(server.state().effects.len(), 1);
}

#[tokio::test]
async fn alternate_replacement_keeps_the_original_account_and_pending_work() {
    repair_at(HOME_SERVER, SAVED_ROUTE).await;
}

#[tokio::test]
async fn a_confirmed_key_replacement_after_dhcp_keeps_pending_work() {
    repair_at(DHCP_FIRST, DHCP_NEXT).await;
}

async fn repair_at(primary: &str, alternate: &str) {
    let server = TestServer::new();
    server.add_vault(VAULT, Holds::AsOwner);
    server.add_item(VAULT, "bank", &login("Bank"));
    let phone = TestRuntime::phone_at(&server, primary).await;
    server.state().desktop = primary == DHCP_FIRST;
    server.state().tls_key = Some([0xab; 32]);
    let first = format!("{DOOR}?pin={}", "ab".repeat(32));
    let mut initial = sign_in_with(&first);
    let RuntimeRequest::SignIn { server_url, .. } = &mut initial else {
        unreachable!()
    };
    *server_url = format!("{primary}/open#{first}");
    phone.request(initial).await.unwrap();
    if primary == DHCP_FIRST {
        let routes = phone.runtime.access().account(&account()).routes.clone();
        let initial = primary.parse().unwrap();
        assert!(routes.discover(&initial));
        routes.answered(&initial, &alternate.parse().unwrap());
    } else {
        phone
            .request(RuntimeRequest::ChangeServerRoute {
                account_id: account(),
                address: alternate.into(),
                remove: false,
            })
            .await
            .unwrap();
    }
    let before = phone.runtime.require_snapshot(&account()).unwrap();
    let original = phone.runtime.known_address(primary);
    let metadata = async |incarnation: &crate::Incarnation| {
        phone
            .runtime
            .platform_storage
            .load_account_metadata(&account(), incarnation)
            .await
            .unwrap()
            .unwrap()
    };
    let other = crate::test_fixtures::other_key_pair();
    let seen = phone
        .runtime
        .keys_to_use(
            &metadata(&before.incarnation).await,
            [("friend".into(), other.public_key.clone())],
        )
        .await
        .unwrap();
    assert!(seen["friend"].is_ok());
    server.state().tls_key = Some([0xcd; 32]);
    phone.accept(phone.edit("bank", "Waiting")).await;
    phone.advance(60_000).await;
    assert_eq!(phone.status().unsent_changes, 1);
    let next = format!("{DOOR}?pin={}", "cd".repeat(32));
    let address = format!("{alternate}/open#{next}");
    let sign_in = || {
        let mut sign_in = sign_in_with(&next);
        let RuntimeRequest::SignIn { server_url, .. } = &mut sign_in else {
            unreachable!()
        };
        server_url.clone_from(&address);
        sign_in
    };
    assert_eq!(
        phone.request(sign_in()).await.unwrap_err().code,
        RuntimeErrorCode::ServerKeyMismatch
    );
    let find = RuntimeRequest::FindServer {
        address: address.clone(),
        insecure_transport_confirmed: false,
    };
    assert!(matches!(
        phone.request(find).await.unwrap(),
        RuntimeResponse::ServerSearched {
            answer: crate::protocol::ServerSearch::KeyChanged
        }
    ));
    let confirm = RuntimeRequest::ConfirmServerKey {
        address: address.clone().into(),
    };
    assert!(matches!(
        phone.request(confirm).await.unwrap(),
        RuntimeResponse::ServerSearched {
            answer: crate::protocol::ServerSearch::Found { .. }
        }
    ));
    assert!(phone.runtime.known_address(primary) == original);
    // A reassigned origin with a matching user ID and login cannot inherit
    // this Device's pending edits or key observations from a different Account.
    let encrypted = server.state().credentials.encrypted_private_key.clone();
    let unrelated = bittery_crypto_core::encrypt(
        &other.private_key,
        &server.state().credentials.master_unlock_key,
    )
    .unwrap();
    server.state().credentials.encrypted_private_key = serde_json::to_string(&unrelated).unwrap();
    assert!(phone.request(sign_in()).await.is_err());
    assert_eq!(phone.runtime.replica.snapshots().len(), 1);
    assert_eq!(phone.status().unsent_changes, 1);
    assert!(phone.runtime.known_address(primary) == original);
    server.state().credentials.encrypted_private_key = encrypted;
    let RuntimeResponse::SignedIn { account_id, .. } = phone.request(sign_in()).await.unwrap()
    else {
        panic!()
    };
    assert_eq!(account_id, account());
    phone.deliver().await;
    assert_eq!(phone.runtime.replica.snapshots().len(), 1);
    assert_eq!(phone.status().unsent_changes, 0);
    assert_eq!(phone.titles()[0].0, "Waiting");
    assert_eq!(server.state().effects.len(), 1);
    assert!(phone.runtime.known_address(primary) == format!("{primary}/open#{next}"));
    let after = phone.runtime.require_snapshot(&account()).unwrap();
    assert!(before.trusted_keys().eq(after.trusted_keys()));
    let known = phone
        .runtime
        .platform_storage
        .load_known_keys(&metadata(&after.incarnation).await)
        .await
        .unwrap();
    assert!(known.fingerprint_of("friend").is_some());
    let routes = phone
        .request(RuntimeRequest::ReadServerRoutes {
            account_id: account(),
        })
        .await
        .unwrap();
    assert!(
        matches!(routes,RuntimeResponse::ServerRoutes { origins: Some(routes) } if routes == [alternate])
    );
}

#[tokio::test]
async fn a_saved_route_does_not_hide_an_accounts_primary_address() {
    let server = TestServer::new();
    server.add_vault(VAULT, Holds::AsOwner);
    let phone = TestRuntime::on_a_phone(&server).await;
    server.state().tls_key = Some([0xab; 32]);
    let door = format!("{DOOR}?pin={}", "ab".repeat(32));
    phone.request(sign_in_with(&door)).await.unwrap();
    let sign_in = || {
        let mut request = sign_in_with(&door);
        let RuntimeRequest::SignIn { server_url, .. } = &mut request else {
            unreachable!()
        };
        *server_url = format!("{SAVED_ROUTE}/open#{door}");
        request
    };
    let RuntimeResponse::SignedIn {
        account_id: second, ..
    } = phone.request(sign_in()).await.unwrap()
    else {
        panic!()
    };
    assert_ne!(second, account());
    phone
        .request(RuntimeRequest::ChangeServerRoute {
            account_id: account(),
            address: SAVED_ROUTE.into(),
            remove: false,
        })
        .await
        .unwrap();
    let RuntimeResponse::SignedIn { account_id, .. } = phone.request(sign_in()).await.unwrap()
    else {
        panic!()
    };
    assert_eq!(account_id, second);
    assert_eq!(phone.runtime.replica.snapshots().len(), 2);
}
