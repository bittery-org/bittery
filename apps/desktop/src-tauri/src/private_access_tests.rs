//! A Desktop hosting two other Devices. Every network socket belongs to the test and
//! listens only on loopback. The phone uses the mobile client identity and its own SQLite copy.
use super::*;
use bittery_client_core::{
    AccountAccessState, AccountStatus, AuthClientConfig, ClientPlatform, RuntimeErrorCode,
    VersionToKeep,
};
use bittery_server::PrivateAccess;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::net::{TcpListener, TcpStream};

async fn phone(path: &Path) -> Arc<NativeRuntime> {
    std::fs::create_dir_all(path).unwrap();
    let secrets = TestStore::new(path).key().unwrap().open(path).unwrap();
    let config = AuthClientConfig::new(
        bittery_client_native::device_id(path).unwrap(),
        ClientPlatform::Mobile,
        env!("CARGO_PKG_VERSION").into(),
    )
    .unwrap()
    .with_system("Android".into())
    .unwrap();
    Arc::new(
        NativeRuntime::open(path, Arc::new(secrets), config)
            .await
            .unwrap(),
    )
}

fn status(device: &NativeRuntime) -> AccountStatus {
    let RuntimeProjection::RuntimeStatus(status) = look(
        device,
        ObservationRequest::RuntimeStatus { account_id: None },
    ) else {
        panic!()
    };
    assert_eq!(status.accounts.len(), 1);
    status.accounts.into_iter().next().unwrap()
}

async fn until(what: &str, observed: impl Fn() -> bool) {
    tokio::time::timeout(Duration::from_secs(30), async {
        while !observed() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting for {what}"));
}

async fn entrance(access: &PrivateAccess, network: &Arc<AtomicBool>) -> String {
    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let allowed = network.clone();
    access
        .listen(socket, move |peer| {
            peer.ip().is_loopback() && allowed.load(Ordering::Acquire)
        })
        .await
        .unwrap()
        .pop()
        .unwrap()
}

fn origin(code: &str) -> &str {
    code.split_once("/open#").unwrap().0
}

async fn sign_in(device: &NativeRuntime, code: &str, secret: &str) -> AccountId {
    let RuntimeResponse::ServerCodeRead {
        address: Some(address),
    } = ask(device, RuntimeRequest::ReadServerCode { text: code.into() }).await
    else {
        panic!()
    };
    let RuntimeResponse::ServerSearched {
        answer:
            ServerSearch::Found {
                server_url,
                sends_mail: false,
            },
    } = ask(
        device,
        RuntimeRequest::FindServer {
            address: address.to_string(),
            insecure_transport_confirmed: false,
        },
    )
    .await
    else {
        panic!()
    };
    let RuntimeResponse::SignedIn { account_id, .. } = ask(
        device,
        RuntimeRequest::SignIn {
            server_url,
            email: EMAIL.into(),
            master_password: PASSWORD.into(),
            secret_key: secret.into(),
            insecure_transport_confirmed: false,
        },
    )
    .await
    else {
        panic!()
    };
    account_id
}

fn route(id: &AccountId, address: &str) -> RuntimeRequest {
    RuntimeRequest::ChangeServerRoute {
        account_id: id.clone(),
        address: address.into(),
        remove: false,
    }
}

fn edit(device: &NativeRuntime, id: &AccountId, title: &str) -> RuntimeRequest {
    let first = items(device, id).items.into_iter().next().unwrap();
    RuntimeRequest::UpdateItem {
        account_id: id.clone(),
        item_id: first.item_id,
        guard: first.edit_guard.unwrap(),
        draft: login(title.into()),
        removed_passkeys: vec![],
        target_vault_id: None,
    }
}

async fn files(device: &NativeRuntime, id: &AccountId) {
    use crate::runtime_host::files::{given, Opened};
    let text = b"a private fixture";
    let upload = RuntimeRequest::UploadAttachment {
        account_id: id.clone(),
        item_id: items(device, id).items[0].item_id.clone(),
        name: "notes.txt".into(),
        content_type: "text/plain".into(),
        file_size: text.len() as u64,
        import_file: None,
        vault_id: None,
    };
    let answer = device
        .core()
        .answer(
            upload,
            Some(given(text.to_vec().into())),
            RequestCancellation::new(),
            |answer| answer,
        )
        .await
        .unwrap();
    let RuntimeResponse::AttachmentUploaded { attachment_id, .. } = answer else {
        panic!()
    };
    let opened = Opened::default();
    let download = RuntimeRequest::DownloadAttachment {
        account_id: id.clone(),
        attachment_id,
    };
    device
        .core()
        .answer(
            download,
            Some(opened.target()),
            RequestCancellation::new(),
            |answer| answer,
        )
        .await
        .unwrap();
    assert_eq!(opened.take().unwrap().as_slice(), text);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs the PostgreSQL prepared for Desktop"]
async fn private_routes_offline_work_and_revoke() {
    let root = tempfile::tempdir().unwrap();
    let home = server(root.path());
    let owner = open(&home, root.path()).await;
    let local_address = home.start(&owner).await.unwrap();
    let access = home.private_access().await.unwrap();
    assert!(access.addresses().await.unwrap().is_empty());
    assert!(!owner.core().local_account_is_open());
    let RuntimeResponse::SignupPrepared { secret_key, .. } =
        ask(&owner, RuntimeRequest::PrepareSignup).await
    else {
        panic!()
    };
    let RuntimeResponse::SignupCompleted {
        account_id: Some(local),
    } = ask(
        &owner,
        RuntimeRequest::CompleteSignup {
            server_url: local_address.clone(),
            email: EMAIL.into(),
            name: "Alice".into(),
            master_password: PASSWORD.into(),
            vault_name: "Personal".into(),
            invitation_token: None,
            insecure_transport_confirmed: false,
        },
    )
    .await
    else {
        panic!()
    };
    assert!(owner.core().local_account_is_open());
    let vault = items(&owner, &local).vaults[0].vault_id.clone();
    ask(
        &owner,
        RuntimeRequest::CreateItem {
            account_id: local.clone(),
            vault_id: vault.clone(),
            draft: login("First".into()),
        },
    )
    .await;
    applied(&owner, &local, 1).await;

    let allowed = Arc::new(AtomicBool::new(true));
    let lan = entrance(&access, &allowed).await;
    let vpn = entrance(&access, &Arc::new(AtomicBool::new(true))).await;
    assert!(!lan.contains(&*secret_key) && !lan.contains(EMAIL));
    assert!(
        lan.contains("?pin=") && lan.split_once('#').unwrap().1 == vpn.split_once('#').unwrap().1
    );
    let remote_path = root.path().join("remote");
    let other = server(&remote_path);
    let desktop = open(&other, &remote_path).await;
    let remote = sign_in(&desktop, &lan, &secret_key).await;
    assert!(!other.folder.exists());
    browser_fill(&desktop, &remote).await;
    let mobile_path = root.path().join("phone");
    let mobile = phone(&mobile_path).await;
    let id = sign_in(&mobile, &lan, &secret_key).await;
    assert_eq!(items(&mobile, &id).items.len(), 1);
    for device in [&owner, &desktop, &mobile] {
        assert_eq!(
            status(device).display_identity.unwrap().uses_desktop_server,
            Some(true)
        );
        let invitation = RuntimeRequest::CreateTeamInvitation {
            account_id: status(device).account_id,
            team_id: "not-needed".into(),
            email: "friend@example.test".into(),
            role: bittery_client_core::server_contract::TeamRole::Member,
            vaults: vec![],
        };
        let rejected = device
            .core()
            .request(invitation, RequestCancellation::new())
            .await
            .unwrap_err();
        assert_eq!(rejected.code, RuntimeErrorCode::AccessDenied);
    }
    // Changing the policy on a paired Device cannot publish a listener.
    ask(
        &mobile,
        RuntimeRequest::SetShareLinksOpen {
            account_id: id.clone(),
            open: true,
        },
    )
    .await;
    assert_eq!(
        home.share_links().await.unwrap().status().await.unwrap(),
        (None, false)
    );
    // Only the owner on the original laptop can turn publishing on. A paired
    // phone may then create a link, and loses that ability again when it stops.
    let first = items(&mobile, &id).items[0].item_id.clone();
    let share = || RuntimeRequest::CreateShare {
        account_id: id.clone(),
        item_id: first.clone(),
        draft: bittery_client_core::CreateShareDraft {
            access_mode: bittery_client_core::server_contract::ShareLinkAccessMode::Anyone,
            expires_in: bittery_client_core::ShareExpiration::OneDay,
            is_one_time_use: true,
            allowed_email: None,
            show_sender_name: false,
            include_one_time_secret: false,
        },
    };
    assert!(mobile
        .core()
        .request(share(), RequestCancellation::new())
        .await
        .is_err());
    crate::share_links::change(
        &home,
        &owner,
        publication(&local, "https://share.example.test:57253"),
    )
    .await
    .unwrap();
    let RuntimeResponse::ShareLinkCreated { link, .. } = ask(&mobile, share()).await else {
        panic!()
    };
    assert!(link
        .share_url
        .starts_with("https://share.example.test:57253/share/"));
    crate::share_links::change(
        &home,
        &owner,
        crate::tauri_api::SetOutsideLinksArgs {
            account_id: local.as_str().to_owned(),
            master_password: None,
            url: None,
        },
    )
    .await
    .unwrap();
    assert!(mobile
        .core()
        .request(share(), RequestCancellation::new())
        .await
        .is_err());
    ask(&desktop, route(&remote, origin(&vpn))).await;
    ask(&mobile, route(&id, &vpn)).await;
    for value in [
        "http://127.0.0.1:1",
        "https://a@localhost",
        "https://127.0.0.1/other",
        "https://127.0.0.1?query",
    ] {
        assert!(mobile
            .core()
            .request(route(&id, value), RequestCancellation::new())
            .await
            .is_err());
    }
    let different = format!("{}?pin={}", lan.split_once('?').unwrap().0, "01".repeat(32));
    let refused = mobile
        .core()
        .request(route(&id, &different), RequestCancellation::new())
        .await
        .unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::ServerKeyMismatch);

    // Stay on the alternate origin after the first network disappears.
    allowed.store(false, Ordering::Release);
    tokio::time::timeout(Duration::from_secs(5), async {
        while access.addresses().await.unwrap().len() != 1 {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    assert!(
        TcpStream::connect(origin(&lan).trim_start_matches("https://"))
            .await
            .is_err()
    );
    ask(&desktop, RuntimeRequest::NetworkReturned).await;
    ask(&mobile, RuntimeRequest::NetworkReturned).await;
    files(&desktop, &remote).await;
    ask(
        &desktop,
        RuntimeRequest::SetVaultImage {
            account_id: remote.clone(),
            vault_id: vault.clone(),
            image: "iVBORw0KGgpmaXh0dXJl".into(),
        },
    )
    .await;
    until("picture", || {
        items(&mobile, &id).vaults[0].image_url.is_some()
    })
    .await;
    let image = items(&mobile, &id).vaults[0].image_url.clone().unwrap();
    assert!(image.starts_with(origin(&lan)));
    let (picture, pin) = desktop.core().server_picture(image).unwrap();
    assert!(pin.is_some());
    let request = other.client.request(
        reqwest::Method::GET,
        bittery_client_native::exact_http_url(&picture).unwrap(),
    );
    let (_, bytes) = other.client.send_picture(request, pin).await.unwrap();
    assert_eq!(bytes, b"\x89PNG\r\n\x1a\nfixture");

    // Sign out still has one chance to end the Session while only the
    // alternate address is reachable. The owner's Devices list is authoritative.
    let devices = async || {
        let RuntimeResponse::DeviceSessions { sessions } = ask(
            &owner,
            RuntimeRequest::ReadDeviceSessions {
                account_id: local.clone(),
            },
        )
        .await
        else {
            panic!()
        };
        sessions.len()
    };
    assert_eq!(devices().await, 3);
    ask(
        &desktop,
        RuntimeRequest::SignOut {
            account_id: remote.clone(),
        },
    )
    .await;
    tokio::time::timeout(Duration::from_secs(5), async {
        while devices().await != 2 {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("Sign out should end the remote Session through the remaining address");

    // Withdrawing a healthy alternative must drop the stream that is keeping this
    // phone online. The picture in its Replica already belongs to the stable origin.
    ask(
        &mobile,
        RuntimeRequest::ChangeServerRoute {
            account_id: id.clone(),
            address: origin(&vpn).into(),
            remove: true,
        },
    )
    .await;
    assert!(items(&mobile, &id).vaults[0]
        .image_url
        .as_ref()
        .unwrap()
        .starts_with(origin(&lan)));
    until("offline after route withdrawal", || {
        status(&mobile).offline.is_some()
    })
    .await;
    assert_eq!(registration(&other, &vpn).await.unwrap(), 200);

    // Local writes survive a restart and an address change, including an edit at both ends.
    let vpn_socket = origin(&vpn).trim_start_matches("https://");
    let mut silent = TcpStream::connect(vpn_socket).await.unwrap();
    home.controller().await.unwrap().off().await.unwrap();
    use tokio::io::AsyncReadExt;
    let read = tokio::time::timeout(Duration::from_secs(2), silent.read_u8())
        .await
        .unwrap();
    assert!(read.is_err());
    assert!(TcpStream::connect(vpn_socket).await.is_err());
    assert!(registration(&other, &lan).await.is_err());
    assert_eq!(registration(&home, &local_address).await.unwrap(), 200);
    ask(&mobile, edit(&mobile, &id, "Phone edit")).await;
    ask(
        &mobile,
        RuntimeRequest::CreateItem {
            account_id: id.clone(),
            vault_id: vault.clone(),
            draft: login("Offline".into()),
        },
    )
    .await;
    until("last successful Sync", || {
        status(&mobile)
            .offline
            .and_then(|offline| offline.complete_at)
            .is_some()
    })
    .await;
    assert_eq!(status(&mobile).unsent_changes, 2);
    mobile.shutdown().await.unwrap();
    drop(mobile);
    ask(&owner, edit(&owner, &local, "Laptop edit")).await;
    applied(&owner, &local, 2).await;
    let mobile = phone(&mobile_path).await;
    ask(
        &mobile,
        RuntimeRequest::QuickUnlock {
            account_id: id.clone(),
            master_password: PASSWORD.into(),
        },
    )
    .await;
    assert_eq!(status(&mobile).unsent_changes, 2);
    let RuntimeResponse::ServerRoutes {
        origins: Some(saved),
    } = ask(
        &mobile,
        RuntimeRequest::ReadServerRoutes {
            account_id: id.clone(),
        },
    )
    .await
    else {
        panic!()
    };
    assert!(saved.is_empty());
    assert!(items(&mobile, &id).vaults[0]
        .image_url
        .as_ref()
        .unwrap()
        .starts_with(origin(&lan)));
    allowed.store(true, Ordering::Release);
    let fresh = entrance(&access, &allowed).await;
    ask(&mobile, route(&id, &fresh)).await;
    assert_eq!(status(&mobile).account_id, id);
    until("catch-up with a choice", || {
        status(&mobile).unsent_changes == 0
            && items(&mobile, &id)
                .items
                .iter()
                .any(|item| item.own_version.is_some())
    })
    .await;
    let conflict = items(&mobile, &id)
        .items
        .into_iter()
        .find(|item| item.own_version.is_some())
        .unwrap();
    ask(
        &mobile,
        RuntimeRequest::ChooseVersion {
            account_id: id.clone(),
            operation_id: conflict.own_version.unwrap().operation_id,
            keep: VersionToKeep::Own,
            guard: conflict.edit_guard.unwrap(),
        },
    )
    .await;
    until("one copy and the chosen version", || {
        let all = items(&owner, &local).items;
        all.len() == 2
            && all
                .iter()
                .any(|i| matches!(&i.data,PublicItemDraft::Login(d) if d.title=="Phone edit"))
    })
    .await;
    let RuntimeResponse::DeviceSessions { sessions } = ask(
        &owner,
        RuntimeRequest::ReadDeviceSessions {
            account_id: local.clone(),
        },
    )
    .await
    else {
        panic!()
    };
    let phone = sessions.iter().find(|s| s.platform == "mobile").unwrap();
    ask(
        &owner,
        RuntimeRequest::RevokeDeviceSession {
            account_id: local.clone(),
            session_id: phone.id.clone(),
        },
    )
    .await;
    until("revoked Device signed out", || {
        status(&mobile).access == AccountAccessState::SignedOut
    })
    .await;
    allowed.store(false, Ordering::Release);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(access.addresses().await.unwrap().is_empty());
    assert!(registration(&other, &fresh).await.is_err());
    desktop.shutdown().await.unwrap();
    mobile.shutdown().await.unwrap();
    owner.shutdown().await.unwrap();
    home.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "needs the PostgreSQL prepared for Desktop"]
async fn a_phone_that_missed_the_move_keeps_its_account_and_offline_edits() {
    let root = tempfile::tempdir().unwrap();
    let home = server(root.path());
    let owner = open(&home, root.path()).await;
    let (local, secret) = new_local_account(&home, &owner).await;
    let vault = items(&owner, &local).vaults[0].vault_id.clone();
    let save = |title: &str| RuntimeRequest::CreateItem {
        account_id: local.clone(),
        vault_id: vault.clone(),
        draft: login(title.into()),
    };
    ask(&owner, save("First")).await;
    applied(&owner, &local, 1).await;

    let allowed = Arc::new(AtomicBool::new(true));
    let lan = entrance(&home.private_access().await.unwrap(), &allowed).await;
    let path = root.path().join("phone");
    let mobile = phone(&path).await;
    let id = sign_in(&mobile, &lan, &secret).await;
    let drive = tempfile::tempdir().unwrap();
    let key = bittery_server::new_backup_key();
    home.backups()
        .await
        .unwrap()
        .configure(drive.path(), &key)
        .await
        .unwrap();
    // Reserve the new address while the old one is still in use.
    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    home.controller().await.unwrap().off().await.unwrap();
    ask(&mobile, edit(&mobile, &id, "Saved offline")).await;
    assert_eq!(status(&mobile).unsent_changes, 1);
    mobile.shutdown().await.unwrap();
    drop(mobile);

    ask(&owner, save("After the last backup")).await;
    applied(&owner, &local, 2).await;
    let file = home
        .retire(&owner, local.as_str().to_owned(), &key)
        .await
        .unwrap();
    owner.shutdown().await.unwrap();
    drop(owner);
    assert!(registration(&home, &lan).await.is_err());

    let destination = tempfile::tempdir().unwrap();
    let target = server(destination.path());
    let host = open(&target, destination.path()).await;
    let server_url = target.restore(&host, file, key, true).await.unwrap();
    ask(
        &host,
        RuntimeRequest::SignIn {
            server_url,
            email: EMAIL.into(),
            master_password: PASSWORD.into(),
            secret_key: secret.to_string(),
            insecure_transport_confirmed: false,
        },
    )
    .await;
    assert!(host.core().local_account_is_open());
    let link = target
        .private_access()
        .await
        .unwrap()
        .listen(socket, |peer| peer.ip().is_loopback())
        .await
        .unwrap()
        .pop()
        .unwrap();
    assert_ne!(origin(&lan), origin(&link));

    let mobile = phone(&path).await;
    ask(
        &mobile,
        RuntimeRequest::QuickUnlock {
            account_id: id.clone(),
            master_password: PASSWORD.into(),
        },
    )
    .await;
    assert_eq!(status(&mobile).unsent_changes, 1);
    ask(&mobile, route(&id, &link)).await;
    until("catch up after the move", || {
        status(&mobile).unsent_changes == 0 && items(&mobile, &id).items.len() == 2
    })
    .await;
    assert_eq!(status(&mobile).account_id, id);
    assert_eq!(
        status(&mobile)
            .display_identity
            .unwrap()
            .uses_desktop_server,
        Some(true)
    );

    // The former host can use the same credentials without restarting its retired Server.
    let retired = server(root.path());
    let second = open(&retired, root.path()).await;
    assert!(!retired.resume(&second).await.unwrap());
    assert!(second.core().needs_move_reminder());
    let other = sign_in(&second, &link, &secret).await;
    assert!(!second.core().needs_move_reminder());
    let synced = items(&second, &other);
    assert_eq!(synced.items.len(), 2);
    for title in ["Saved offline", "After the last backup"] {
        assert!(synced
            .items
            .iter()
            .any(|row| matches!(&row.data, PublicItemDraft::Login(d) if d.title == title)));
    }
    assert!(second.core().has_local_account());
    assert!(!second.core().is_local_account(&other));
    second.shutdown().await.unwrap();
    retired.stop().await;
    mobile.shutdown().await.unwrap();
    host.shutdown().await.unwrap();
    target.stop().await;
}
