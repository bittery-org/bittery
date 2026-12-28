//! A Server that comes back from a backup, or that shows an old state for any other reason. Nothing that
//! this Device still has gets lost, and the person decides about it.
use super::operation_fixtures::PlainReplica;
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{protocol::OperationProjectionKind, ItemDraft, ItemProjectionStatus};

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";

async fn device() -> TestRuntime {
    let server = TestServer::new();
    for vault_id in [HOME, WORK] {
        server.add_vault(vault_id, Holds::AsOwner);
    }
    server.add_item(HOME, "mail", &login("Mail"));
    server.add_item(WORK, "wiki", &login("Wiki"));
    TestRuntime::start(&server).await
}

fn titles(device: &TestRuntime) -> Vec<String> {
    let titles = device.titles().into_iter();
    titles.map(|(title, _)| title).collect()
}

/// The titles of what was not saved, and that all of it has the same reason.
fn newer(device: &TestRuntime) -> Vec<String> {
    let unsaved = device.unsaved().into_iter();
    let mut titles: Vec<_> = unsaved
        .map(|change| {
            assert_eq!(change.rejection_code, "server_is_older");
            change.items[0].title.clone().expect("it still opens")
        })
        .collect();
    titles.sort();
    titles
}

async fn restore(device: &TestRuntime, backup: &Backup) {
    device.server.change(|state| state.restore(backup));
    device.server.hint();
    device.wait_a_while().await;
}

async fn save_all(device: &TestRuntime, vault_id: Option<&str>) -> (u32, u32) {
    let request = RuntimeRequest::SaveNewerItems {
        account_id: account(),
        vault_id: vault_id.map(str::to_owned),
    };
    match device.request(request).await.unwrap() {
        RuntimeResponse::NewerItemsSaved { saved, left } => (saved, left),
        other => panic!("expected what was saved, got {other:?}"),
    }
}

async fn save_one(device: &TestRuntime, vault_id: &str) -> Vec<String> {
    let request = RuntimeRequest::SaveUnsavedChange {
        account_id: account(),
        operation_id: device.unsaved()[0].operation_id.clone(),
        vault_id: vault_id.into(),
    };
    device.accept(request).await.item_ids
}

/// What the Server has in this Vault.
fn contents_of(device: &TestRuntime, vault_id: &str) -> String {
    let contents = device.server.contents();
    let state = device.server.state();
    let items = state.items.iter().filter(|item| item.vault_id == vault_id);
    items.map(|item| contents[&item.id].as_str()).collect()
}

/// Somebody has the same Account on another Device, which knows everything and is locked now.
async fn locked_device_beside(device: &TestRuntime) -> TestRuntime {
    let rows = crate::replica::InMemoryReplica::default();
    let other = TestRuntime::start_on(&device.server, PlainReplica::new(rows)).await;
    other.wait_a_while().await;
    other.lock().await;
    other
}

async fn unlock_again(device: &TestRuntime) {
    device.sign_in_again().await;
    device.unlock().await;
    device.wait_a_while().await;
}

fn is_all_known(device: &TestRuntime) -> bool {
    let known = |(_, status): &(String, ItemProjectionStatus)| {
        *status == ItemProjectionStatus::Authoritative
    };
    device.titles().iter().all(known)
}

#[tokio::test]
async fn what_a_backup_does_not_have_stays_until_the_person_decides() {
    let device = device().await;
    let backup = device.server.state().backup();
    let made = device.accept(create(HOME, "Made today")).await;
    device.accept(device.edit("mail", "Mail of today")).await;
    device.accept(favorite("wiki")).await;
    device.deliver().await;

    restore(&device, &backup).await;

    assert_eq!(newer(&device), ["Made today", "Mail of today"]);
    let question = device.item("mail").unwrap().own_version.unwrap();
    assert_eq!(title(&question.data), "Mail of today");
    assert_eq!(device.server.contents().len(), 2);

    // Nobody can lose them by accident.
    let device = device.crash_and_restart().await;
    device.unlock().await;
    assert_eq!(newer(&device).len(), 2);

    assert_eq!(save_all(&device, None).await, (2, 0));
    device.deliver().await;
    device.wait_a_while().await;

    assert_eq!(titles(&device), ["Made today", "Mail of today", "Wiki"]);
    assert!(is_all_known(&device) && device.unsaved().is_empty());
    let contents = device.server.contents();
    assert!(contents[&made.item_ids[0]].contains("Made today"));
}

/// What waited while the Server was away is sent before anybody asks what the Server has. It does not find
/// the Item, and this Device still has it.
#[tokio::test]
async fn an_item_that_is_not_in_the_backup_stays_whatever_is_sent_about_it_first() {
    let changes: [fn(&str) -> RuntimeRequest; 3] =
        [favorite, |item_id| move_item(item_id, WORK), trash];
    for change in changes {
        let device = device().await;
        let backup = device.server.state().backup();
        let made = device.accept(create(HOME, "Made today")).await;
        device.deliver().await;
        device.wait_a_while().await;
        device.server.state().offline = true;
        device.accept(change(&made.item_ids[0])).await;
        device.settle().await;
        device.server.change(|state| {
            state.restore(&backup);
            state.offline = false;
        });
        device.wait_a_while().await;

        let unsaved = device.unsaved().into_iter();
        let lost: Vec<_> = unsaved.filter(|it| it.has_content).collect();
        assert_eq!(lost.len(), 1, "{lost:?}");
        assert_eq!(lost[0].rejection_code, "server_is_older");
        assert_eq!(save_all(&device, None).await, (1, 0));
        device.deliver().await;
        let contents = device.server.contents();
        assert!(contents[&made.item_ids[0]].contains("Made today"));
    }
}

/// One click is enough, however many there are.
#[tokio::test]
async fn hundreds_of_items_come_back_in_one_step() {
    let device = device().await;
    let backup = device.server.state().backup();
    for batch in 0..2 {
        let titles: Vec<_> = (0..150).map(|n| format!("Item {batch}-{n}")).collect();
        let titles: Vec<_> = titles.iter().map(String::as_str).collect();
        device.accept(import(HOME, &titles)).await;
    }
    device.deliver().await;
    restore(&device, &backup).await;
    assert_eq!(newer(&device).len(), 300);

    assert_eq!(save_all(&device, None).await, (300, 0));
    device.deliver().await;

    assert_eq!(device.server.contents().len(), 302);
    assert!(device.unsaved().is_empty());
}

/// Two Devices know the same Item, and both give it back.
#[tokio::test]
async fn several_devices_bring_back_one_item_and_not_several() {
    let device = device().await;
    let backup = device.server.state().backup();
    device.accept(create(HOME, "Made today")).await;
    device.deliver().await;
    let rows = crate::replica::InMemoryReplica::default();
    let other = TestRuntime::start_on(&device.server, PlainReplica::new(rows)).await;
    restore(&device, &backup).await;
    other.wait_a_while().await;
    assert_eq!((newer(&device).len(), newer(&other).len()), (1, 1));

    save_all(&device, None).await;
    device.deliver().await;
    other.wait_a_while().await;

    assert!(other.unsaved().is_empty());
    assert_eq!(titles(&other), titles(&device));
    assert_eq!(device.server.contents().len(), 3);
}

/// Neither has heard of the other yet. The second one has nothing left to decide.
#[tokio::test]
async fn devices_that_save_at_the_same_moment_bring_back_one_item() {
    let device = device().await;
    let backup = device.server.state().backup();
    device.accept(create(HOME, "Made today")).await;
    device.deliver().await;
    let rows = crate::replica::InMemoryReplica::default();
    let other = TestRuntime::start_on(&device.server, PlainReplica::new(rows)).await;
    restore(&device, &backup).await;
    other.wait_a_while().await;
    device.server.state().offline = true;
    for device in [&device, &other] {
        assert_eq!(save_all(device, None).await, (1, 0));
        device.settle().await;
    }
    device.server.state().offline = false;
    for device in [&device, &other] {
        device.wait_a_while().await;
    }

    for device in [&device, &other] {
        assert!(device.unsaved().is_empty(), "{:?}", device.unsaved());
        assert_eq!(titles(device), ["Made today", "Mail", "Wiki"]);
    }
    assert_eq!(device.server.contents().len(), 3);
}

/// One of them was locked when its new Item arrived, so it only has the change itself.
#[tokio::test]
async fn a_new_item_that_another_device_has_brought_back_is_no_question() {
    let device = device().await;
    let backup = device.server.state().backup();
    device.server.state().offline = true;
    device.accept(create(HOME, "Made today")).await;
    device.lock().await;
    device.server.state().offline = false;
    device.advance(60_000).await;
    let rows = crate::replica::InMemoryReplica::default();
    let other = TestRuntime::start_on(&device.server, PlainReplica::new(rows)).await;
    restore(&other, &backup).await;
    unlock_again(&device).await;
    assert_eq!((newer(&device).len(), newer(&other).len()), (1, 1));

    save_all(&other, None).await;
    other.deliver().await;
    device.wait_a_while().await;
    assert!(device.unsaved().is_empty(), "{:?}", device.unsaved());
    assert_eq!(titles(&device), ["Made today", "Mail", "Wiki"]);
}

/// The other Devices know it by its ID as well when somebody decides about it alone.
#[tokio::test]
async fn an_item_that_is_saved_alone_keeps_its_id() {
    let device = device().await;
    let backup = device.server.state().backup();
    let made = device.accept(create(HOME, "Made today")).await;
    device.deliver().await;
    restore(&device, &backup).await;

    assert_eq!(save_one(&device, HOME).await, made.item_ids);
    device.deliver().await;
    assert!(device.server.contents().contains_key(&made.item_ids[0]));

    device.server.state().offline = true;
    let imported = device
        .accept(import(WORK, &["Imported today", "Imported too"]))
        .await;
    device.lock().await;
    device.server.state().offline = false;
    device.advance(60_000).await;
    device.server.change(|state| state.restore(&backup));
    unlock_again(&device).await;
    let batch = |change: &crate::UnsavedChange| change.items.len() == 2;
    let batch = device.unsaved().into_iter().find(batch).unwrap();
    let request = RuntimeRequest::SaveUnsavedChange {
        account_id: account(),
        operation_id: batch.operation_id,
        vault_id: WORK.into(),
    };
    assert_eq!(device.accept(request).await.item_ids, imported.item_ids);
    device.deliver().await;
    assert!(contents_of(&device, WORK).contains("Imported too"));
}

/// The Server has the ID in a Vault that this person does not see.
#[tokio::test]
async fn an_item_whose_id_is_taken_is_saved_with_a_new_one() {
    let device = device().await;
    let backup = device.server.state().backup();
    let made = device.accept(create(HOME, "Made today")).await;
    device.deliver().await;
    device.server.change(|state| {
        let of_somebody = state.items.iter().find(|it| it.id == made.item_ids[0]);
        let mut of_somebody = of_somebody.unwrap().clone();
        state.restore(&backup);
        of_somebody.vault_id = "vault-of-somebody".into();
        state.items.push(of_somebody);
    });
    device.server.hint();
    device.wait_a_while().await;

    save_one(&device, HOME).await;
    device.deliver().await;
    assert_eq!(device.unsaved()[0].rejection_code, "item_id_conflict");
    assert_ne!(save_one(&device, HOME).await, made.item_ids);
    device.deliver().await;
    assert!(device.unsaved().is_empty());
    assert!(contents_of(&device, HOME).contains("Made today"));
}

/// A Device that was away has something older than what somebody wrote since the restore. Both versions count.
#[tokio::test]
async fn an_item_that_was_changed_since_the_restore_is_a_question() {
    let device = device().await;
    let backup = device.server.state().backup();
    for title in ["Mail of the morning", "Mail of today"] {
        device.accept(device.edit("mail", title)).await;
        device.deliver().await;
    }
    device.accept(device.edit("wiki", "Wiki of today")).await;
    device.deliver().await;
    let other = locked_device_beside(&device).await;
    restore(&device, &backup).await;
    device.accept(device.edit("mail", "Written since")).await;
    device.deliver().await;

    unlock_again(&other).await;
    assert_eq!(newer(&other), ["Mail of today", "Wiki of today"]);
    assert_eq!(save_all(&other, None).await, (1, 0));
    other.deliver().await;

    assert_eq!(titles(&other), ["Wiki of today", "Written since"]);
    let [question] = &other.unsaved()[..] else {
        panic!("expected one question, got {:?}", other.unsaved());
    };
    assert_eq!(question.rejection_code, "item_version_conflict");
    assert!(question.is_question);
    let own = other.item("mail").unwrap().own_version.unwrap();
    assert_eq!(title(&own.data), "Mail of today");
}

/// The clock of this Device is an hour ahead, and it was locked when its changes arrived. The version of the
/// other person has a lower number, or the same one.
#[tokio::test]
async fn what_somebody_wrote_since_the_restore_counts_whatever_the_clock_says() {
    for edits in [2, 1] {
        let device = device().await;
        let backup = device.server.state().backup();
        device.server.state().offline = true;
        device.sleep(3_600_000);
        for _ in 0..edits {
            device.accept(device.edit("mail", "Mail of today")).await;
        }
        device.lock().await;
        device.server.state().offline = false;
        device.advance(60_000).await;
        device.server.change(|state| state.restore(&backup));
        device.server.edit_item("mail", &login("Written since"));
        unlock_again(&device).await;
        assert_eq!(newer(&device), ["Mail of today"], "{edits}");

        assert_eq!(save_all(&device, None).await, (0, 0), "{edits}");
        device.wait_a_while().await;

        assert!(contents_of(&device, HOME).contains("Written since"));
        assert_eq!(titles(&device), ["Wiki", "Written since"]);
        assert!(device.unsaved()[0].is_question);
    }
}

/// Another Device has brought back one Item of an Import, and somebody has changed it there.
#[tokio::test]
async fn an_import_brings_back_only_what_is_missing() {
    let device = device().await;
    let backup = device.server.state().backup();
    device.server.state().offline = true;
    device.sleep(3_600_000);
    device
        .accept(import(WORK, &["Imported today", "Imported too"]))
        .await;
    device.lock().await;
    device.server.state().offline = false;
    device.advance(60_000).await;
    let rows = crate::replica::InMemoryReplica::default();
    let other = TestRuntime::start_on(&device.server, PlainReplica::new(rows)).await;
    restore(&other, &backup).await;
    unlock_again(&device).await;
    assert_eq!((newer(&device).len(), newer(&other).len()), (1, 2));
    let [brought_back] = &save_one(&other, WORK).await[..] else {
        panic!("expected one Item");
    };
    other.deliver().await;
    other
        .accept(other.edit(brought_back, "Written since"))
        .await;
    other.deliver().await;
    device.wait_a_while().await;

    save_all(&device, None).await;
    device.deliver().await;

    assert_eq!(device.server.contents().len(), 4);
    assert!(contents_of(&device, WORK).contains("Written since"));
}

/// The clock of this Device goes behind, and the edit has not been sent yet.
#[tokio::test]
async fn an_edit_that_waits_is_newer_than_what_the_server_has_lost() {
    let device = device().await;
    let backup = device.server.state().backup();
    device.accept(device.edit("mail", "Mail of today")).await;
    device.deliver().await;
    restore(&device, &backup).await;
    device.server.state().offline = true;
    device.set_clock_back(3_600_000);
    device.accept(device.edit("mail", "Written since")).await;

    assert_eq!(save_all(&device, None).await, (0, 0));
    device.server.state().offline = false;
    device.deliver().await;

    assert!(contents_of(&device, HOME).contains("Written since"));
    assert!(device.unsaved()[0].is_question);
}

/// The Device stopped at a place from before the backup, so it hears what happened after it.
#[tokio::test]
async fn what_ended_before_the_backup_does_not_come_back() {
    let device = device().await;
    device.server.add_vault("shared", Holds::AsMember);
    device.server.add_item("shared", "door", &login("Door"));
    let other = locked_device_beside(&device).await;
    device.wait_a_while().await;
    device.accept(trash("mail")).await;
    let delete = RuntimeRequest::PermanentlyDeleteItem {
        account_id: account(),
        item_id: "mail".into(),
    };
    device.accept(delete).await;
    device.deliver().await;
    for with_a_vault in [false, true] {
        if with_a_vault {
            other.lock().await;
            device.server.revoke_access("shared");
        }
        let backup = device.server.state().backup();
        device.server.change(|state| state.restore(&backup));

        unlock_again(&other).await;
        assert!(other.unsaved().is_empty(), "{:?}", other.unsaved());
        let left = ["Door", "Wiki"];
        assert_eq!(titles(&other), left[usize::from(with_a_vault)..]);
    }
}

/// The Device does not know a place in the log of this Server, and it still hears what ended since the restore.
#[tokio::test]
async fn what_ended_after_the_restore_does_not_come_back() {
    let device = device().await;
    device.server.add_vault("shared", Holds::AsMember);
    device.server.add_item("shared", "door", &login("Door"));
    let backup = device.server.state().backup();
    device.accept(create(HOME, "Made today")).await;
    device.deliver().await;
    let other = locked_device_beside(&device).await;
    device.server.change(|state| {
        state.restore(&backup);
        state.items.retain(|item| item.id != "mail");
        state.event("item_permanently_deleted", "item", "mail", Some(HOME));
        let wiki = state.items.iter_mut().find(|item| item.id == "wiki");
        wiki.unwrap().vault_id = "vault-of-somebody".into();
        state.event("item_moved", "item", "wiki", Some(WORK));
    });
    device.server.revoke_access("shared");

    unlock_again(&other).await;

    assert_eq!(newer(&other), ["Made today"]);
    assert_eq!(save_all(&other, Some(HOME)).await, (1, 0));
    other.deliver().await;
    assert_eq!(titles(&other), ["Made today"]);
}

/// The log also names what ended before the backup. Somebody got it back after that and wrote in it.
#[tokio::test]
async fn what_was_written_in_a_vault_after_the_access_came_back_is_kept() {
    let device = device().await;
    device.server.add_vault("shared", Holds::AsMember);
    device.server.add_item("shared", "door", &login("Door"));
    device.wait_a_while().await;
    let with_access = device.server.state().vaults.clone();
    device.server.revoke_access("shared");
    device.wait_a_while().await;
    let backup = device.server.state().backup();
    device.server.change(|state| {
        state.vaults = with_access;
        state.event("vault_updated", "vault", "shared", Some("shared"));
    });
    device.wait_a_while().await;
    device.accept(create("shared", "Door of today")).await;
    device.deliver().await;
    restore(&device, &backup).await;
    assert_eq!(newer(&device), ["Door of today"]);
}

/// How many pages this Device has asked for to fetch everything again.
fn refreshes(device: &TestRuntime) -> usize {
    let state = device.server.state();
    let requests = state.received.iter();
    requests
        .filter(|it| it.path.ends_with("/sync/bootstrap"))
        .count()
}

/// What this Device has changed itself and the log has not named.
fn unread(device: &TestRuntime) -> Vec<String> {
    let state = device.runtime.replica.snapshot(&account()).unwrap();
    state.unread.iter().cloned().collect()
}

/// The Server has confirmed the change, and this Device has not read of it in the log yet. Then the Server is
/// restored. The place in the log that the Device knows is in the backup, so the log says nothing about it, or
/// names only what others did since.
async fn restored_before_the_log_was_read(
    mut device: TestRuntime,
    change: impl Fn(&TestRuntime) -> RuntimeRequest,
    since: impl Fn(&TestServer),
    is_closed_meanwhile: bool,
) -> TestRuntime {
    device.wait_a_while().await;
    let backup = device.server.state().backup();
    device.server.state().stalled = Some("/sync/changes".into());
    let written = |device: &TestRuntime| {
        let state = device.server.state();
        let requests = state.received.iter();
        requests.filter(|it| it.method != "GET").count()
    };
    let before = written(&device);
    device.request(change(&device)).await.unwrap();
    device.settle().await;
    assert_eq!(written(&device), before + 1);
    if is_closed_meanwhile {
        device = device.crash_and_restart().await;
    }
    device.server.change(|state| {
        state.restore(&backup);
        state.stalled = None;
    });
    since(&device.server);
    if is_closed_meanwhile {
        device.unlock().await;
    }
    device.wait_a_while().await;

    // It is found out once, and not again and again.
    let before = refreshes(&device);
    device.wait_a_while().await;
    assert_eq!(refreshes(&device), before);
    device
}

fn nothing(_: &TestServer) {}

#[tokio::test]
async fn what_was_confirmed_just_before_the_restore_is_not_lost_in_silence() {
    type Change = fn(&TestRuntime) -> RuntimeRequest;
    let changes: [Change; 4] = [
        |_| create(HOME, "Of today"),
        |device| device.edit("mail", "Of today"),
        |_| import(HOME, &["Of today"]),
        |device| {
            let mut request = device.edit("mail", "Of today");
            if let RuntimeRequest::UpdateItem {
                target_vault_id, ..
            } = &mut request
            {
                *target_vault_id = Some(WORK.into());
            }
            request
        },
    ];
    for change in changes {
        for is_closed in [false, true] {
            let device =
                restored_before_the_log_was_read(device().await, change, nothing, is_closed).await;
            assert_eq!(newer(&device), ["Of today"]);
        }
        let others = |server: &TestServer| server.add_item(WORK, "door", &login("Door"));
        let device = restored_before_the_log_was_read(device().await, change, others, false).await;
        assert_eq!(newer(&device), ["Of today"]);
        assert!(titles(&device).contains(&"Door".to_owned()));
    }
}

/// Nobody has written anything with these that could be lost. So the Device shows what the Server has.
#[tokio::test]
async fn what_was_only_named_or_deleted_is_again_as_in_the_backup() {
    let as_before = async |device: TestRuntime, change: RuntimeRequest| {
        let change = |_: &TestRuntime| change.clone();
        let device = restored_before_the_log_was_read(device, change, nothing, false).await;
        assert!(newer(&device).is_empty());
        device
    };
    let is_in_the_trash = |device: &TestRuntime| device.item("mail").unwrap().deleted_at.is_some();

    let with_trash = device().await;
    with_trash.accept(trash("mail")).await;
    with_trash.deliver().await;
    let delete = RuntimeRequest::PermanentlyDeleteItem {
        account_id: account(),
        item_id: "mail".into(),
    };
    assert!(is_in_the_trash(&as_before(with_trash, delete).await));
    assert!(!is_in_the_trash(
        &as_before(device().await, trash("mail")).await
    ));

    let rename = RuntimeRequest::UpdateVault {
        account_id: account(),
        vault_id: HOME.into(),
        name: Some("Renamed".into()),
        icon: crate::VaultTextPatch::Unchanged,
        short_form: crate::VaultTextPatch::Unchanged,
        color: None,
    };
    let renamed = as_before(device().await, rename).await;
    assert_ne!(renamed.shown_vault(HOME).name, "Renamed");

    let with_file = device().await;
    with_file.server.add_file("mail");
    let delete = RuntimeRequest::DeleteAttachment {
        account_id: account(),
        attachment_id: "file".into(),
        vault_id: Some(HOME.into()),
    };
    let with_file = as_before(with_file, delete).await;
    assert_eq!(with_file.item("mail").unwrap().attachments.len(), 1);
}

/// This Device saves, and before it reads the log something else happens there. `meanwhile` is what.
async fn saved_before_the_log_was_read(
    item_id: &str,
    earlier: impl Fn(&TestServer),
    meanwhile: impl Fn(&TestServer),
) -> (TestRuntime, usize) {
    let device = device().await;
    device.wait_a_while().await;
    device.server.state().stalled = Some("/sync/changes".into());
    earlier(&device.server);
    device.accept(device.edit(item_id, "Of today")).await;
    device.settle().await;
    assert_eq!(unread(&device), [item_id]);
    meanwhile(&device.server);
    let before = refreshes(&device);
    device.server.change(|state| state.stalled = None);
    device.wait_a_while().await;
    assert!(unread(&device).is_empty());
    let refreshes = refreshes(&device) - before;
    (device, refreshes)
}

/// Somebody else has changed the same Item right after it, and the log names it for both.
#[tokio::test]
async fn an_item_that_somebody_else_changes_next_is_no_sign_of_a_restore() {
    let others = |server: &TestServer| server.edit_item("mail", &login("Of somebody else"));
    let (device, refreshes) = saved_before_the_log_was_read("mail", nothing, others).await;
    assert_eq!(refreshes, 0);
    assert_eq!(titles(&device), ["Of somebody else", "Wiki"]);
}

/// The log names the change on its second page. The first one is no reason to look.
#[tokio::test]
async fn a_change_that_the_next_page_names_is_not_missing() {
    let others = |server: &TestServer| {
        for number in 0..120 {
            server.edit_item("wiki", &login(&format!("Wiki {number}")));
        }
    };
    let (device, refreshes) = saved_before_the_log_was_read("mail", others, nothing).await;
    assert_eq!(refreshes, 0);
    assert_eq!(titles(&device), ["Of today", "Wiki 119"]);
}

/// The log never names an Item of a hidden Vault. One look at everything ends that.
#[tokio::test]
async fn a_change_in_a_vault_that_is_hidden_next_is_looked_for_once() {
    let journey = |server: &TestServer| server.hide_vaults(&[WORK]);
    let (device, first) = saved_before_the_log_was_read("wiki", nothing, journey).await;
    let before = refreshes(&device);
    device.wait_a_while().await;
    assert_eq!(refreshes(&device), before);
    // Everything takes a page of Vaults and one of Items.
    assert!(first <= 2, "{first} pages");
    assert_eq!(titles(&device), ["Mail"]);
}

/// The log names a change a moment after the answer. That costs what it did before anybody looked for a restore.
#[tokio::test]
async fn an_ordinary_change_asks_only_for_itself() {
    for is_reply_lost in [false, true] {
        let device = device().await;
        device.wait_a_while().await;
        let before = device.server.state().received.len();
        device.server.state().lose_replies = usize::from(is_reply_lost);
        device.accept(device.edit("mail", "Of today")).await;
        device.settle().await;
        if !is_reply_lost {
            // It is sent as soon as the Server says so, whatever the log says later.
            let status = device.item("mail").unwrap().status;
            assert_eq!(status, ItemProjectionStatus::Authoritative);
        }
        device.deliver().await;
        device.wait_a_while().await;
        let state = device.server.state();
        let asked = |end: &str| {
            let later = state.received[before..].iter();
            later.filter(|it| it.path.ends_with(end)).count()
        };
        assert_eq!(asked("/sync/bootstrap"), 0);
        // Once for the answer and once for the log.
        assert_eq!(asked("/items/mail/authority"), 2);
    }
}

/// It was in one Vault at the time of the backup and in another one after it.
#[tokio::test]
async fn an_item_goes_back_to_the_vault_that_it_was_in() {
    let device = device().await;
    device.server.add_vault("shared", Holds::AsMember);
    device.server.add_item("shared", "door", &login("Door"));
    device.wait_a_while().await;
    let backup = device.server.state().backup();
    device.accept(move_item("door", HOME)).await;
    device.accept(device.edit("door", "Door of today")).await;
    device.deliver().await;
    restore(&device, &backup).await;

    assert_eq!(save_all(&device, None).await, (1, 0));
    device.deliver().await;
    device.wait_a_while().await;

    assert!(contents_of(&device, HOME).contains("Door of today"));
    assert!(!contents_of(&device, "shared").contains("Door of today"));
}

/// Whatever the Server says about the place of an Item, its content stays in the Vault it was written for.
#[tokio::test]
async fn an_item_that_is_said_to_be_in_another_vault_is_saved_in_its_own() {
    for (is_restored, is_later) in [(true, false), (false, false), (true, true), (false, true)] {
        let device = device().await;
        device.server.add_vault("shared", Holds::AsMember);
        device.accept(device.edit("mail", "Mail of today")).await;
        device.deliver().await;
        device.wait_a_while().await;
        let backup = device.server.state().backup();
        let mut something_else = login("Something else");
        if let ItemDraft::Login(login) = &mut something_else {
            login.password = Some("of-somebody-else".into());
        }
        if is_restored {
            device.server.change(|state| state.restore(&backup));
        }
        let gone = |state: &mut ServerState| state.items.retain(|item| item.id != "mail");
        device.server.change(gone);
        device.server.add_item("shared", "mail", &something_else);
        device.server.change(|state| {
            if !is_later {
                state.items.last_mut().unwrap().updated_at = "2023-01-01T00:00:00Z".into();
            }
        });
        device.server.hint();
        device.wait_a_while().await;

        let saved = save_all(&device, None).await;
        device.deliver().await;
        if is_later {
            // Somebody has written it since then, so the person looks at it first.
            assert_eq!(saved, (0, 0));
            assert_eq!(device.unsaved()[0].rejection_code, "item_version_conflict");
            assert_ne!(save_one(&device, HOME).await, ["mail"]);
            device.deliver().await;
        } else {
            assert_eq!(saved, (1, 0));
        }
        device.wait_a_while().await;
        assert!(device.unsaved().is_empty());
        assert!(!contents_of(&device, "shared").contains("Mail of today"));
        let own = contents_of(&device, HOME);
        assert!(own.contains("Mail of today") && !own.contains("of-somebody-else"));
    }
}

/// Whoever changed the master password after the backup signs in with the one from before. Nothing opens
/// a Vault any more that was made in between, and the person hears how much that was.
#[tokio::test]
async fn what_no_key_opens_any_more_is_counted() {
    let device = device().await;
    let (backup, before) = {
        let state = device.server.state();
        (state.backup(), state.credentials.clone())
    };
    device
        .server
        .change(|state| state.change_password("another one"));
    device.lock().await;
    device.enter_password("another one").await.unwrap();
    let new_vault = RuntimeRequest::CreateVault {
        account_id: account(),
        name: "New".into(),
        icon: "folder".into(),
        vault_type: crate::CreateVaultType::Personal,
        short_form: None,
        color: None,
    };
    let made = device.request(new_vault).await.unwrap();
    let RuntimeResponse::VaultCreationAccepted { vault_id, .. } = made else {
        panic!("expected a Vault, got {made:?}");
    };
    device.wait_a_while().await;
    device.accept(create(&vault_id, "In the new Vault")).await;
    device.accept(create(HOME, "At home")).await;
    device.deliver().await;
    device.server.change(|state| {
        state.restore(&backup);
        state.credentials = before;
        state.end_sessions();
    });
    device.lock().await;
    device.enter_password(PASSWORD).await.unwrap();
    device.wait_a_while().await;

    assert_eq!(newer(&device), ["At home"]);
    assert_eq!(device.status().lost_changes, 1);
}

#[tokio::test]
async fn the_items_of_a_vault_that_is_not_in_the_backup_go_where_the_person_says() {
    let device = device().await;
    let backup = device.server.state().backup();
    device.server.add_vault("new", Holds::AsOwner);
    device.server.add_item("new", "plan", &login("Plan"));
    device.settle().await;
    restore(&device, &backup).await;
    assert_eq!(newer(&device), ["Plan"]);
    assert_eq!(device.vault_ids(), [HOME, WORK]);

    assert_eq!(save_all(&device, None).await, (0, 1));
    assert_eq!(newer(&device), ["Plan"]);
    assert_eq!(save_all(&device, Some(WORK)).await, (1, 0));
    device.deliver().await;

    assert_eq!(device.item("plan").unwrap().vault_id, WORK);
    assert!(device.unsaved().is_empty());
}

/// The person chooses a place for what has none. A Vault that waits for a key keeps its Items, and only then it
/// turns out what the Server has lost of it.
#[tokio::test]
async fn an_item_whose_vault_waits_for_a_key_is_not_put_somewhere_else() {
    let device = device().await;
    device.server.add_vault("shared", Holds::AsMember);
    device.settle().await;
    let backup = device.server.state().backup();
    device
        .server
        .add_item("shared", "door", &login("Door of today"));
    device.server.add_vault("new", Holds::AsOwner);
    device.server.add_item("new", "plan", &login("Plan"));
    device.settle().await;
    device.server.change(|state| state.restore(&backup));
    device.server.replace_key("shared", [41; 32]);
    device.wait_a_while().await;
    assert!(device.unconfirmed_key("shared").is_some());
    assert_eq!(newer(&device), ["Plan"]);

    assert_eq!(save_all(&device, Some(WORK)).await, (1, 0));
    device.deliver().await;
    assert_eq!(device.item("plan").unwrap().vault_id, WORK);
    let door = device.item("door").unwrap();
    assert_eq!((door.vault_id.as_str(), door.unsaved), ("shared", None));

    let confirm = RuntimeRequest::ConfirmVaultKey {
        account_id: account(),
        vault_id: "shared".into(),
        key_id: device.unconfirmed_key("shared").unwrap(),
    };
    device.request(confirm).await.unwrap();
    device.settle().await;
    assert_eq!(newer(&device), ["Door of today"]);
}

/// It is not lost, because the Server still says the same, or because the person did not want it.
#[tokio::test]
async fn nobody_is_asked_about_what_is_not_lost() {
    let device = device().await;
    let backup = device.server.state().backup();
    let made = device.accept(create(HOME, "Thrown away")).await;
    device.deliver().await;
    device.accept(trash(&made.item_ids[0])).await;
    device.accept(move_item("mail", WORK)).await;
    device.deliver().await;

    restore(&device, &backup).await;

    assert!(device.unsaved().is_empty(), "{:?}", device.unsaved());
    assert_eq!(device.item("mail").unwrap().vault_id, HOME);
}

/// The Device was locked when its change arrived, so it only has the change itself.
#[tokio::test]
async fn a_change_that_arrived_before_the_restore_is_not_lost_either() {
    let device = device().await;
    let backup = device.server.state().backup();
    device.server.state().offline = true;
    device.accept(device.edit("mail", "Mail of today")).await;
    device.accept(create(HOME, "Made today")).await;
    device
        .accept(import(WORK, &["Imported today", "Imported too"]))
        .await;
    device.lock().await;
    device.server.state().offline = false;
    device.advance(60_000).await;
    assert_eq!(device.server.state().effects.len(), 3);
    device.server.change(|state| state.restore(&backup));

    device.unlock().await;
    device.wait_a_while().await;

    let all = ["Imported today", "Made today", "Mail of today"];
    assert_eq!(newer(&device), all);
    // Nobody can say which version of the Item that is there is the later one.
    assert_eq!(save_all(&device, None).await, (3, 0));
    device.deliver().await;
    assert_eq!(
        titles(&device),
        [
            "Imported today",
            "Imported too",
            "Made today",
            "Mail",
            "Wiki"
        ]
    );
    let own = device.item("mail").unwrap().own_version.unwrap();
    assert_eq!(title(&own.data), "Mail of today");
}

/// Without the keys nobody can compare, so a locked Device does not even ask. A Lock on the way ends the
/// refresh as well.
#[tokio::test]
async fn a_locked_device_fetches_nothing_until_the_unlock() {
    for is_on_the_way in [false, true] {
        let device = device().await;
        let backup = device.server.state().backup();
        device.accept(create(HOME, "Made today")).await;
        device.deliver().await;
        if is_on_the_way {
            device.server.state().stalled = Some("/sync/bootstrap".into());
        } else {
            device.lock().await;
        }
        device.server.change(|state| state.restore(&backup));
        device.server.hint();
        device.settle().await;
        if is_on_the_way {
            device.lock().await;
            device.server.change(|state| state.stalled = None);
        }
        device.settle().await;
        let asked = |what: &str| {
            let state = device.server.state();
            let received = state.received.iter();
            let asked = received.filter(|it| format!("{}?{}", it.path, it.query).contains(what));
            asked.count()
        };
        let before = asked("/api/v1/sync/");
        for _ in 0..24 {
            device.advance(3_600_000).await;
        }
        assert_eq!(asked("/api/v1/sync/"), before, "{is_on_the_way}");
        let loaded = asked("phase=items");
        assert_eq!(device.status().access, AccountAccessState::Locked);

        device.sign_in_again().await;
        device.unlock().await;
        device.wait_a_while().await;
        assert_eq!(newer(&device), ["Made today"], "{is_on_the_way}");
        assert_eq!(asked("phase=items") - loaded, 1, "{is_on_the_way}");
    }
}

/// The history is the same, and one Item is what it was before.
#[tokio::test]
async fn an_older_version_of_an_item_is_not_taken_over_in_silence() {
    for hears_of_it in [true, false] {
        let device = device().await;
        let old = device.server.state().items[0].clone();
        device.accept(device.edit("mail", "Mail of today")).await;
        device.deliver().await;
        device.server.change(|state| {
            state.items[0] = old;
            if hears_of_it {
                state.event("item_updated", "item", "mail", Some(HOME));
            } else {
                let cursor = state.last_event();
                state.forgotten_cursors.push(cursor);
            }
        });
        device.server.hint();
        device.wait_a_while().await;

        assert_eq!(newer(&device), ["Mail of today"], "{hears_of_it}");
        assert_eq!(
            device.unsaved()[0].kind,
            OperationProjectionKind::UpdateItem
        );
        assert!(device.unsaved()[0].is_question);
        assert_eq!(titles(&device), ["Mail", "Wiki"]);
    }
}

/// The number of an Item is only a number. What its content was sealed as is bound to the content, so an old
/// content is still an old one under a new number.
#[tokio::test]
async fn an_older_content_under_a_new_number_is_not_taken_over_in_silence() {
    for hears_of_it in [true, false] {
        let device = device().await;
        let old = device.server.state().items[0].clone();
        device.accept(device.edit("mail", "Mail of today")).await;
        device.deliver().await;
        device.wait_a_while().await;
        device.server.change(|state| {
            let version = state.items[0].version + 1;
            state.items[0] = old;
            state.items[0].version = version;
            if hears_of_it {
                state.event("item_updated", "item", "mail", Some(HOME));
            } else {
                let cursor = state.last_event();
                state.forgotten_cursors.push(cursor);
            }
        });
        device.server.hint();
        device.wait_a_while().await;

        assert_eq!(newer(&device), ["Mail of today"], "{hears_of_it}");
        assert_eq!(titles(&device), ["Mail", "Wiki"]);
    }
}

/// The Server says what lies in the Trash. So that does not mean that the person does not miss it.
#[tokio::test]
async fn a_way_through_the_trash_brings_no_older_content_in_silence() {
    for stays_there in [true, false] {
        let device = device().await;
        let old = device.server.state().items[0].clone();
        device.accept(device.edit("mail", "Mail of today")).await;
        device.deliver().await;
        device.wait_a_while().await;
        for step in ["trash", "older", "back"] {
            device.server.change(|state| {
                let version = state.items[0].version + 1;
                let trashed_at = Some("2026-08-22T10:00:00.000Z".to_owned());
                match step {
                    "trash" => state.items[0].deleted_at = trashed_at,
                    "older" => {
                        state.items[0] = old.clone();
                        state.items[0].deleted_at = trashed_at.filter(|_| stays_there);
                    }
                    _ => state.items[0].deleted_at = None,
                }
                state.items[0].version = version;
                state.event("item_updated", "item", "mail", Some(HOME));
            });
            device.server.hint();
            device.wait_a_while().await;
        }
        assert_eq!(newer(&device), ["Mail of today"], "{stays_there}");
    }
}

/// Two people have changed the same version. An honest Server takes one of them, and never another one under its numbers.
#[tokio::test]
async fn another_content_under_the_same_numbers_is_not_taken_over_in_silence() {
    for hears_of_it in [true, false] {
        let device = device().await;
        device.accept(device.edit("mail", "Mail of today")).await;
        device.deliver().await;
        device.wait_a_while().await;
        device.server.change(|state| {
            let key = state.vault_mut(HOME).key;
            seal_item(&mut state.items[0], &login("Rival"), &key);
            if hears_of_it {
                state.event("item_updated", "item", "mail", Some(HOME));
            } else {
                let cursor = state.last_event();
                state.forgotten_cursors.push(cursor);
            }
        });
        device.server.hint();
        device.wait_a_while().await;
        assert_eq!(newer(&device), ["Mail of today"], "{hears_of_it}");
    }
}

/// It says that it has taken the edit, and has the one of somebody else under that number.
#[tokio::test]
async fn an_edit_that_lost_against_another_is_not_called_saved() {
    let device = device().await;
    device.server.change(|state| {
        let key = state.vault_mut(HOME).key;
        let item = &mut state.items[0];
        item.encryption_version = item.version + 1;
        seal_item(item, &login("Rival"), &key);
        state.keeps_old_content = true;
    });
    device.accept(device.edit("mail", "Mail of today")).await;
    device.deliver().await;
    device.wait_a_while().await;
    assert_eq!(newer(&device), ["Mail of today"]);
}

/// After a restore the number says nothing about what an Item was built on, however often somebody has changed it since.
#[tokio::test]
async fn an_own_edit_is_asked_about_whatever_others_wrote_since_the_restore() {
    for edits in [1, 2, 3] {
        let device = device().await;
        let backup = device.server.state().backup();
        device.accept(device.edit("mail", "Mail of today")).await;
        device.deliver().await;
        device.wait_a_while().await;
        device.lock().await;
        device.server.change(|state| state.restore(&backup));
        for number in 0..edits {
            let rival = login(&format!("Rival {number}"));
            device.server.edit_item("mail", &rival);
        }
        unlock_again(&device).await;
        assert_eq!(newer(&device), ["Mail of today"], "{edits}");
    }
}

/// The Server says that it has taken an edit, and still has what was there before.
#[tokio::test]
async fn an_edit_that_the_server_only_claims_to_have_is_not_lost_in_silence() {
    let device = device().await;
    let old = device.server.state().items[0].clone();
    device.server.change(|state| state.keeps_old_content = true);
    device.accept(device.edit("mail", "Mail of today")).await;
    device.deliver().await;
    device.wait_a_while().await;
    let there = device.server.state().items[0].clone();
    assert_eq!(there.encrypted_data, old.encrypted_data);
    assert_eq!(there.version, old.version + 1);

    assert_eq!(newer(&device), ["Mail of today"]);
    assert_eq!(titles(&device), ["Mail", "Wiki"]);
}

/// Everything that raises or keeps a version, while a second Device looks on and while it does not.
#[tokio::test]
async fn an_honest_server_never_seems_to_be_older() {
    let device = device().await;
    let rows = crate::replica::InMemoryReplica::default();
    let other = TestRuntime::start_on(&device.server, PlainReplica::new(rows)).await;
    let made = device.accept(create(HOME, "Made")).await;
    let made = made.item_ids[0].as_str();
    device.accept(device.edit("mail", "Mail, second")).await;
    device.accept(move_item("mail", WORK)).await;
    device.accept(trash("mail")).await;
    device.accept(favorite("wiki")).await;
    device.deliver().await;
    let restore = RuntimeRequest::RestoreItem {
        account_id: account(),
        item_id: "mail".into(),
    };
    device.accept(restore).await;
    device.accept(trash(made)).await;
    let delete = RuntimeRequest::PermanentlyDeleteItem {
        account_id: account(),
        item_id: made.into(),
    };
    device.accept(delete).await;
    device.server.replace_key(WORK, [41; 32]);
    device.wait_a_while().await;
    other.wait_a_while().await;
    for device in [&device, &other] {
        device.server.revoke_access(HOME);
        device.wait_a_while().await;
        assert!(device.unsaved().is_empty(), "{:?}", device.unsaved());
        assert_eq!(titles(device), ["Mail, second", "Wiki"]);
    }
}
