//! Somebody changes an Item and puts it into another Vault in the same form.
use super::test_files::{chosen, Objects};
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{protocol::OperationProjectionKind, ItemDraft};

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";
const SPARE: &str = "vault-spare";
const NEW: &str = "only for me";

/// `bank` lies in a Vault with others, and `home` belongs to this person alone.
async fn device() -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_vault(SPARE, Holds::AsOwner);
    server.add_vault(WORK, Holds::AsMember);
    server.add_item(WORK, "bank", &with_password("Bank", "of everybody"));
    server.add_file("bank");
    TestRuntime::start(&server).await
}

fn with_password(title: &str, password: &str) -> ItemDraft {
    let mut draft = login(title);
    if let ItemDraft::Login(login) = &mut draft {
        login.password = Some(password.into());
    }
    draft
}

fn edit_and_move(device: &TestRuntime, title: &str) -> RuntimeRequest {
    edit_and_move_to(device, title, HOME)
}

fn edit_and_move_to(device: &TestRuntime, title: &str, vault_id: &str) -> RuntimeRequest {
    let mut request = device.edit_to("bank", with_password(title, NEW));
    if let RuntimeRequest::UpdateItem {
        target_vault_id, ..
    } = &mut request
    {
        *target_vault_id = Some(vault_id.into());
    }
    request
}

fn place(device: &TestRuntime) -> String {
    let state = device.server.state();
    let bank = state.items.iter().find(|item| item.id == "bank").unwrap();
    bank.vault_id.clone()
}

/// The paths of everything that changed something at the Server, or wanted to.
fn writes(device: &TestRuntime) -> Vec<String> {
    let state = device.server.state();
    let writes = state.received.iter().filter(|it| it.method != "GET");
    writes.map(|it| it.path.clone()).collect()
}

async fn save_in(device: &TestRuntime, vault_id: &str) -> Accepted {
    let [unsaved] = &device.unsaved()[..] else {
        panic!("one change was not saved")
    };
    let request = RuntimeRequest::SaveUnsavedChange {
        account_id: account(),
        operation_id: unsaved.operation_id.clone(),
        vault_id: vault_id.into(),
    };
    device.accept(request).await
}

/// It is one step, and what the person sees is already so before the Server has answered.
#[tokio::test]
async fn an_edit_that_also_moves_is_one_change() {
    let device = device().await;
    let before = writes(&device).len();
    device.server.state().offline = true;

    device.accept(edit_and_move(&device, "My bank")).await;

    let shown = device.item("bank").unwrap();
    assert_eq!(
        (title(&shown.data).as_str(), shown.vault_id.as_str()),
        ("My bank", HOME)
    );
    assert_eq!(shown.attachments[0].name, "notes.txt");
    device.server.state().offline = false;
    device.deliver().await;

    assert_eq!(writes(&device)[before..], ["/api/v1/items/bank/moves"]);
    assert_eq!(place(&device), HOME);
    let content = &device.server.contents()["bank"];
    assert!(content.contains(NEW));
    // The password from before is in the history, as after every edit.
    assert!(content.contains("of everybody"));
    assert!(device.unsaved().is_empty());
}

#[tokio::test]
async fn the_same_vault_is_an_ordinary_edit() {
    let device = device().await;
    let request = edit_and_move_to(&device, "Our bank", WORK);
    device.accept(request).await;
    device.deliver().await;
    assert_eq!(writes(&device).last().unwrap(), "/api/v1/items/bank");
    assert_eq!(place(&device), WORK);
}

/// The Server says no. Then the Item is as it was, and what the person wrote waits for them.
#[tokio::test]
async fn a_refused_one_is_kept_and_goes_to_the_vault_that_the_person_chooses() {
    let device = device().await;
    device.server.state().offline = true;
    device.accept(edit_and_move(&device, "My bank")).await;
    // Somebody else was faster.
    device.server.state().offline = false;
    device
        .server
        .edit_item("bank", &with_password("Bank", "newer"));
    device.deliver().await;

    assert_eq!(place(&device), WORK);
    assert!(!device.server.contents()["bank"].contains(NEW));
    let [unsaved] = &device.unsaved()[..] else {
        panic!("one change was not saved")
    };
    assert_eq!(unsaved.kind, OperationProjectionKind::MoveItem);
    assert!(unsaved.has_content && !unsaved.is_question);
    assert_eq!(unsaved.vault_id, HOME);
    assert_eq!(unsaved.items[0].title.as_deref(), Some("My bank"));

    // Nobody can lose it by accident.
    let device = device.crash_and_restart().await;
    device.unlock().await;
    let saved = save_in(&device, HOME).await;
    device.deliver().await;

    let contents = device.server.contents();
    assert!(contents[&saved.item_ids[0]].contains(NEW));
    assert!(!contents["bank"].contains(NEW));
    assert!(device.unsaved().is_empty());
}

#[tokio::test]
async fn one_that_no_longer_fits_the_item_is_kept_for_the_chosen_vault() {
    let device = device().await;
    let late = edit_and_move(&device, "My bank");
    device
        .server
        .edit_item("bank", &with_password("Bank", "newer"));
    device.settle().await;
    let before = writes(&device).len();

    let answer = device.request(late).await.unwrap();

    assert!(matches!(answer, RuntimeResponse::ItemEditNotSaved { .. }));
    device.deliver().await;
    assert_eq!(writes(&device).len(), before);
    assert_eq!(device.unsaved()[0].vault_id, HOME);
    save_in(&device, HOME).await;
    device.deliver().await;
    assert!(!device.server.contents()["bank"].contains(NEW));
}

/// The Vault that it goes to has a new key, and the change is sealed again with what the person wrote.
#[tokio::test]
async fn a_new_key_of_the_target_keeps_what_the_person_wrote() {
    let device = device().await;
    device.server.state().offline = true;
    device.accept(edit_and_move(&device, "My bank")).await;
    device.server.replace_key(HOME, [41; 32]);
    device.server.state().offline = false;
    device.deliver().await;
    device.wait_a_while().await;
    if let Some(key_id) = device.unconfirmed_key(HOME) {
        let request = RuntimeRequest::ConfirmVaultKey {
            account_id: account(),
            vault_id: HOME.into(),
            key_id,
        };
        device.request(request).await.unwrap();
        device.deliver().await;
    }

    assert_eq!(place(&device), HOME);
    assert!(device.server.contents()["bank"].contains(NEW));
}

/// The new files belong to the Vault that the person has chosen, and to no other.
#[tokio::test]
async fn files_wait_for_the_move_and_never_reach_another_vault() {
    for is_refused in [false, true] {
        let device = device().await;
        let storage = Arc::new(Objects::default());
        device.runtime.install_object_storage(Arc::new(storage));
        device.server.state().offline = true;
        device.accept(edit_and_move(&device, "My bank")).await;
        device.server.state().offline = false;
        if is_refused {
            device
                .server
                .edit_item("bank", &with_password("Bank", "newer"));
        }
        let content = b"what the file says";
        let mut request = upload("bank", content);
        if let RuntimeRequest::UploadAttachment { vault_id, .. } = &mut request {
            *vault_id = Some(HOME.into());
        }
        let answer = device.request_with(request, chosen(content)).await;
        let rename = RuntimeRequest::RenameAttachment {
            account_id: account(),
            attachment_id: "file".into(),
            name: "mine.txt".into(),
            vault_id: Some(HOME.into()),
        };
        let renamed = device.request(rename).await;
        let delete = RuntimeRequest::DeleteAttachment {
            account_id: account(),
            attachment_id: "file".into(),
            vault_id: Some(HOME.into()),
        };
        let deleted = device.request(delete).await;

        let about_files: Vec<_> = writes(&device)
            .into_iter()
            .filter(|path| path.contains("attachment"))
            .collect();
        if is_refused {
            // The first one was waiting when the Server refused the change.
            assert_eq!(answer.unwrap_err().code, RuntimeErrorCode::NotApplied);
            for refused in [renamed, deleted] {
                assert_eq!(
                    refused.unwrap_err().code,
                    RuntimeErrorCode::AuthorityMissing
                );
            }
            assert!(about_files.is_empty(), "{about_files:?}");
        } else {
            answer.unwrap();
            renamed.unwrap();
            deleted.unwrap();
            assert_eq!(place(&device), HOME);
            assert_eq!(about_files.len(), 4, "{about_files:?}");
        }
    }
}

/// The Server comes back from a backup in which the Item is still in the Vault with the others.
#[tokio::test]
async fn what_a_restored_server_has_lost_goes_back_to_the_same_vault() {
    let device = device().await;
    let backup = device.server.state().backup();
    device.accept(edit_and_move(&device, "My bank")).await;
    device.deliver().await;
    device.server.change(|state| state.restore(&backup));
    device.server.hint();
    device.wait_a_while().await;
    assert_eq!(place(&device), WORK);
    let before = writes(&device).len();

    let request = RuntimeRequest::SaveNewerItems {
        account_id: account(),
        vault_id: None,
    };
    device.request(request).await.unwrap();
    device.deliver().await;

    assert_eq!(writes(&device)[before..], ["/api/v1/items/bank/moves"]);
    assert_eq!(place(&device), HOME);
    assert!(device.server.contents()["bank"].contains(NEW));
    assert!(device.unsaved().is_empty());
}

/// It still says what was in the Vault that stays at home, wherever the Item was to go. After the journey
/// the person can decide about it.
#[tokio::test]
async fn a_refused_one_rests_while_the_vault_that_it_left_stays_at_home() {
    #[derive(Clone, Copy, Debug)]
    enum Refused {
        AtOnce,
        WithALaterEdit,
        WithAnotherMove,
    }
    use Refused::*;
    for refused in [AtOnce, WithALaterEdit, WithAnotherMove] {
        let device = device().await;
        let first = edit_and_move(&device, "My bank");
        let newer = with_password("Bank", "newer");
        if let AtOnce = refused {
            device.server.edit_item("bank", &newer);
            device.settle().await;
            device.request(first).await.unwrap();
        } else {
            device.server.state().offline = true;
            device.accept(first).await;
            let later = match refused {
                WithAnotherMove => edit_and_move_to(&device, "My bank", SPARE),
                _ => device.edit_to("bank", with_password("My bank", "a later thought")),
            };
            device.accept(later).await;
            device.server.state().offline = false;
            device.server.edit_item("bank", &newer);
            device.deliver().await;
        }
        assert_eq!(device.unsaved().len(), 1, "{refused:?}");

        for (hidden, shown) in [(&[WORK][..], 0), (&[], 1)] {
            device.server.hide_vaults(hidden);
            device.server.hint();
            device.wait_a_while().await;
            assert_eq!(device.vault_ids().len(), 3 - hidden.len());
            assert_eq!(device.unsaved().len(), shown, "{refused:?}");
            let state = device.runtime.replica.snapshot(&account()).unwrap();
            assert_eq!(state.operations.len(), 1, "{refused:?}");
            assert_eq!(device.item("bank").is_some(), shown == 1, "{refused:?}");
        }
    }
}
