//! Moving an Item to another Account at another Server: it arrives as a whole, or it stays.
use super::test_files::{Answer as Upload, Objects, Saved};
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{ItemDraft, PasswordHistoryEntry};

const HOME: &str = "vault-home";
const THERE: &str = "vault-there";

fn whole_login() -> ItemDraft {
    let ItemDraft::Login(mut data) = login("Bank") else {
        unreachable!("this is a Login")
    };
    data.totp_secret = Some("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ".into());
    data.password_history = vec![PasswordHistoryEntry {
        password: "an earlier one".into(),
        changed_at: "2026-01-01T00:00:00Z".into(),
    }];
    let passkey = serde_json::json!({
        "credentialId": "credential", "rpId": "bank.example", "rpName": "Bank",
        "userHandle": "handle", "userName": "user", "userDisplayName": "User",
        "privateKey": "private key", "publicKey": "public key", "algorithm": -7, "signCount": 3,
        "transports": ["internal"], "createdAt": "2026-01-01T00:00:00Z"
    });
    data.passkeys = vec![serde_json::from_value(passkey).unwrap()];
    ItemDraft::Login(data)
}

struct Two {
    device: TestRuntime,
    here: Arc<TestServer>,
    there: Arc<TestServer>,
    storage: Arc<Objects>,
}

/// `bank` is a favorite with the file `notes.txt`. The other Account has an empty Vault.
async fn two() -> Two {
    let (here, there) = (TestServer::new(), TestServer::new());
    here.add_vault(HOME, Holds::AsOwner);
    here.add_item(HOME, "bank", &whole_login());
    here.add_file("bank");
    here.change(|state| state.items[0].favorite = true);
    there.add_vault(THERE, Holds::AsOwner);
    let device = TestRuntime::start_with_two_accounts(&here, &there).await;
    let storage = Objects::holding("file", stored_file(HOME));
    let installed = Arc::new(storage.clone());
    device.runtime.install_object_storage(installed);
    Two {
        device,
        here,
        there,
        storage,
    }
}

fn moving() -> RuntimeRequest {
    RuntimeRequest::MoveItemToAccount {
        account_id: account(),
        item_id: "bank".into(),
        target_account_id: other_account(),
        target_vault_id: THERE.into(),
    }
}

/// What people find at a Server outside of its Trash.
fn found(server: &TestServer) -> Vec<String> {
    let contents = server.contents();
    let state = server.state();
    let found = state.items.iter().filter(|item| item.deleted_at.is_none());
    found.map(|item| contents[&item.id].clone()).collect()
}

impl Two {
    /// The move did not happen: the original is as it was, and nobody finds a copy.
    fn assert_stayed(&self, content: &[String], when: &str) {
        assert_eq!(found(&self.here), content, "{when}");
        assert!(found(&self.there).is_empty(), "{when}");
        assert!(self.device.unsaved().is_empty(), "{when}");
    }
}

#[tokio::test]
async fn an_item_arrives_with_everything_and_the_original_is_in_the_trash() {
    let two = two().await;
    let content = found(&two.here);

    let answer = two.device.request(moving()).await.unwrap();
    two.device.deliver().await;

    let RuntimeResponse::ItemMovedToAccount {
        account_id,
        item_id,
    } = answer
    else {
        panic!("it says where the Item is")
    };
    assert_eq!(account_id, other_account());
    assert!(content[0].contains("an earlier one") && content[0].contains("private key"));
    assert_eq!(found(&two.there), content);
    assert!(found(&two.here).is_empty());
    assert!(two.here.state().items[0].deleted_at.is_some());
    let copy = two.there.state().items[0].clone();
    assert_eq!(copy.id, item_id);
    assert!(copy.favorite);
    let saved = Saved::default();
    let download = RuntimeRequest::DownloadAttachment {
        account_id: other_account(),
        attachment_id: copy.attachments[0].id.clone(),
    };
    let downloaded = two.device.request_with(download, saved.target()).await;
    downloaded.unwrap();
    assert_eq!(saved.file().unwrap(), b"text");
}

#[tokio::test]
async fn without_one_of_the_servers_nothing_happens() {
    for is_here in [true, false] {
        let two = two().await;
        let content = found(&two.here);
        let server = if is_here { &two.here } else { &two.there };
        server.change(|state| state.offline = true);

        let refused = two.device.request(moving()).await.unwrap_err();

        assert_eq!(refused.code, RuntimeErrorCode::ConnectionRequired);
        server.change(|state| state.offline = false);
        two.device.deliver().await;
        two.assert_stayed(&content, "offline");
        assert!(two.there.state().items.is_empty());
    }
}

#[tokio::test]
async fn an_item_whose_file_does_not_arrive_stays() {
    let two = two().await;
    let content = found(&two.here);
    *two.storage.answer.lock().unwrap() = Upload::Refuses;
    two.device.request(moving()).await.unwrap_err();
    two.device.deliver().await;
    two.assert_stayed(&content, "refused upload");

    two.storage.stored.lock().unwrap().clear();
    two.device.request(moving()).await.unwrap_err();
    two.device.deliver().await;
    two.assert_stayed(&content, "missing file");
}

/// The person lost the Vault there, and this Device has not heard of it.
#[tokio::test]
async fn a_copy_that_the_other_server_refuses_leaves_nothing_behind() {
    let two = two().await;
    let content = found(&two.here);
    two.there.state().vaults.clear();

    let refused = two.device.request(moving()).await.unwrap_err();

    assert_eq!(refused.code, RuntimeErrorCode::NotApplied);
    two.device.deliver().await;
    two.assert_stayed(&content, "refused");
    let session = two.device.runtime.opened(&other_account()).unwrap();
    assert!(session.shown().unsaved.is_empty());
}

#[tokio::test]
async fn a_file_that_nobody_can_open_keeps_its_item_here() {
    let two = two().await;
    let content = found(&two.here);
    two.here.change(|state| {
        state.items[0].attachments[0].encrypted_attachment_key = "AAAA".into();
        state.event("item_updated", "item", "bank", Some(HOME));
    });

    let refused = two.device.request(moving()).await.unwrap_err();

    assert_eq!(refused.code, RuntimeErrorCode::SourceFailure);
    two.device.deliver().await;
    two.assert_stayed(&content, "unreadable file");
    assert!(two.there.state().items.is_empty());
}

#[tokio::test]
async fn a_change_that_arrives_meanwhile_is_not_lost() {
    let two = two().await;
    let here = two.here.clone();
    *two.storage.meanwhile.lock().unwrap() = Some(Box::new(move || {
        here.edit_item("bank", &login("Bank, new"));
    }));

    let refused = two.device.request(moving()).await.unwrap_err();

    assert_eq!(refused.code, RuntimeErrorCode::NotApplied);
    two.device.deliver().await;
    assert!(found(&two.here)[0].contains("Bank, new"));
    assert!(found(&two.there).is_empty());
}

#[tokio::test]
async fn a_locked_account_takes_nothing_and_a_lock_on_the_way_keeps_the_original() {
    let two = two().await;
    let content = found(&two.here);
    two.there
        .change(|state| state.stalled = Some("attachment-uploads".into()));
    let on_the_way = two.device.begin(moving(), None);
    two.device.settle().await;
    let lock = RuntimeRequest::Lock {
        account_id: other_account(),
    };
    two.device.request(lock).await.unwrap();
    let ended = on_the_way.await.unwrap().unwrap_err();
    assert_eq!(ended.code, RuntimeErrorCode::Cancelled);
    assert_eq!(found(&two.here), content);

    two.there.change(|state| state.stalled = None);
    two.device.request(moving()).await.unwrap_err();
    assert_eq!(found(&two.here), content);
}

/// The process ends at every place where it waits for the disk or for the first Server.
#[tokio::test]
async fn a_crash_leaves_two_items_and_never_none() {
    let mut left_two = false;
    for steps in 0.. {
        let Two {
            device,
            here,
            there,
            ..
        } = two().await;
        here.steps.stop_after(steps);
        let on_the_way = device.begin(moving(), None);
        device.settle().await;
        let is_done = on_the_way.is_finished();
        on_the_way.abort();
        let _ = on_the_way.await;
        here.steps.go_on();
        let device = device.crash_and_restart().await;
        device.unlock().await;
        device.deliver().await;

        let left = found(&here).len() + found(&there).len();
        assert!((1..=2).contains(&left), "after {steps} steps");
        left_two |= left == 2;
        if is_done {
            assert_eq!((found(&here).len(), found(&there).len()), (0, 1));
            assert!(left_two);
            return;
        }
    }
}

/// Somebody adds a file, or edits the Item, while the original is on its way to the Trash.
#[tokio::test]
async fn what_happens_to_the_original_at_the_last_moment_is_not_lost() {
    for is_a_file in [true, false] {
        let two = two().await;
        two.here.state().stalled = Some("/api/v1/items/bank".into());
        let moved = two.device.begin(moving(), None);
        two.device.settle().await;
        assert_eq!(found(&two.there).len(), 1, "only the Trash is left to do");
        if is_a_file {
            two.here.change(|state| {
                let mut file = state.items[0].attachments[0].clone();
                file.id = "of-somebody-else".into();
                state.items[0].attachments.push(file);
                state.event("item_updated", "item", "bank", Some(HOME));
            });
        } else {
            two.here.edit_item("bank", &login("Bank, changed"));
        }
        two.here.change(|state| state.stalled = None);

        let refused = moved.await.unwrap().unwrap_err();
        assert_eq!(refused.code, RuntimeErrorCode::NotApplied);
        two.device.deliver().await;
        two.device.wait_a_while().await;

        assert!(two.here.state().items[0].deleted_at.is_none());
        let files = two.here.state().items[0].attachments.len();
        assert_eq!(files, if is_a_file { 2 } else { 1 });
        assert!(two.there.state().items[0].deleted_at.is_some());
        assert!(two.device.unsaved().is_empty());
    }
}

/// Somebody adds a file, so the original has to come back from the Trash. Before that is sent, the Account is signed
/// out from another device.
#[tokio::test]
async fn an_original_that_was_not_brought_back_leaves_the_copy() {
    let two = two().await;
    two.here.state().stalled = Some("/api/v1/items/bank".into());
    let moved = two.device.begin(moving(), None);
    two.device.settle().await;
    assert_eq!(found(&two.there).len(), 1, "only the Trash is left to do");
    two.here.change(|state| {
        let mut file = state.items[0].attachments[0].clone();
        file.id = "of-somebody-else".into();
        state.items[0].attachments.push(file);
        state.event("item_updated", "item", "bank", Some(HOME));
        state.stalled = Some("/items/bank/restore".into());
    });
    two.device.settle().await;
    assert!(two.here.state().items[0].deleted_at.is_some());
    two.here.end_sessions(Some("DEVICE_SIGNED_OUT"));
    two.here.change(|state| state.stalled = None);
    let _ = moved.await.unwrap();
    two.device.wait_a_while().await;

    assert!(found(&two.here).is_empty(), "nothing brought it back");
    assert_eq!(found(&two.there).len(), 1);
}

/// The Server refuses the Trash because somebody else was faster with the same. Then the original is not here.
#[tokio::test]
async fn an_original_that_somebody_else_has_trashed_leaves_the_copy() {
    let two = two().await;
    two.here.state().stalled = Some("/api/v1/items/bank".into());
    let moved = two.device.begin(moving(), None);
    two.device.settle().await;
    assert_eq!(found(&two.there).len(), 1, "only the Trash is left to do");
    two.here.change(|state| {
        state.items[0].deleted_at = Some(CREATED_AT.into());
        state.items[0].version += 1;
        state.event("item_deleted", "item", "bank", Some(HOME));
        state.stalled = None;
    });
    let _ = moved.await.unwrap();
    two.device.deliver().await;
    two.device.wait_a_while().await;

    assert!(found(&two.here).is_empty());
    assert_eq!(found(&two.there).len(), 1);
}

/// The other Account loses another Vault while the original is on its way to the Trash. That ends every
/// transfer, and nobody can say any more what became of this one.
#[tokio::test]
async fn an_interruption_at_the_last_moment_never_leaves_both_in_the_trash() {
    let two = two().await;
    two.there.add_vault("vault-other", Holds::AsMember);
    two.device.settle().await;
    two.here.state().stalled = Some("/api/v1/items/bank".into());
    let moved = two.device.begin(moving(), None);
    two.device.settle().await;
    assert_eq!(found(&two.there).len(), 1, "only the Trash is left to do");
    two.there.revoke_access("vault-other");
    two.device.settle().await;
    two.here.change(|state| state.stalled = None);

    assert!(moved.await.unwrap().is_err());
    two.device.wait_a_while().await;
    assert_eq!(found(&two.there).len(), 1);
}

#[tokio::test]
async fn withdrawing_either_accounts_route_cancels_its_part_of_a_move() {
    for uploading in [false, true] {
        let here = TestServer::new();
        let there = TestServer::new();
        here.add_vault(HOME, Holds::AsOwner);
        here.add_item(HOME, "bank", &whole_login());
        here.add_file("bank");
        there.add_vault(THERE, Holds::AsOwner);
        let device = TestRuntime::two_paired_accounts(&here, &there).await;
        let gate = Arc::new(tokio::sync::Semaphore::new(if uploading {
            1000
        } else {
            1
        }));
        let files = Objects::waiting(&gate);
        files
            .stored
            .lock()
            .unwrap()
            .insert("file".into(), stored_file(HOME));
        *files.meanwhile.lock().unwrap() = Some(Box::new(move || {
            gate.forget_permits(1000);
        }));
        device
            .runtime
            .install_object_storage(Arc::new(files.clone()));
        let action = device.begin(moving(), None);
        device.settle().await;
        assert_eq!(files.uploads.load(Ordering::SeqCst), usize::from(uploading));
        assert_eq!(files.running.load(Ordering::SeqCst), 1);
        let issuing = if uploading {
            other_account()
        } else {
            account()
        };
        device
            .request(RuntimeRequest::ChangeServerRoute {
                account_id: issuing,
                address: "https://vpn.test".into(),
                remove: true,
            })
            .await
            .unwrap();
        device.settle().await;
        assert_eq!(
            files.running.load(Ordering::SeqCst),
            0,
            "withdrawal must drop the pending transfer"
        );
        assert!(action.is_finished());
        assert!(action.await.unwrap().is_err());
        assert_eq!(found(&here).len(), 1);
    }
}
