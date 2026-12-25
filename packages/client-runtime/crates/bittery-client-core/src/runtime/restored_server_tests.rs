//! A Server that comes back from a backup, or that shows an old state for any other reason. Nothing that
//! this Device still has gets lost, and the person decides about it.
use super::operation_fixtures::PlainReplica;
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{protocol::OperationProjectionKind, ItemProjectionStatus};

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

/// The answer to its own change is newer than the last place that this Device knows, and the Server still knows
/// that place. No event names the Item, so the next refresh finds out that it is lost.
#[tokio::test]
async fn what_a_device_has_saved_a_moment_ago_is_not_taken_for_deleted() {
    let device = device().await;
    let backup = device.server.state().backup();
    device.server.state().stalled = Some("/sync/changes".into());
    device.accept(create(HOME, "Made today")).await;
    device.settle().await;
    assert_eq!(device.server.contents().len(), 3);
    device.server.change(|state| {
        state.restore(&backup);
        state.stalled = None;
    });
    device.wait_a_while().await;
    assert_eq!(titles(&device), ["Made today", "Mail", "Wiki"]);

    device.server.add_vault("another", Holds::AsOwner);
    device.wait_a_while().await;
    assert_eq!(newer(&device), ["Made today"]);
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

/// The person chooses a place for what has none. An Item that waits for a key has one, so it stays.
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
    assert_eq!(newer(&device), ["Door of today", "Plan"]);

    assert_eq!(save_all(&device, Some(WORK)).await, (1, 1));
    assert_eq!(newer(&device), ["Door of today"]);
    device.deliver().await;
    assert_eq!(device.item("plan").unwrap().vault_id, WORK);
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
    assert_eq!(save_all(&device, None).await, (4, 0));
    device.deliver().await;
    assert_eq!(
        titles(&device),
        [
            "Imported today",
            "Imported too",
            "Made today",
            "Mail of today",
            "Wiki"
        ]
    );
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
