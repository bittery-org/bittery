//! What the local store promises to a person, told as situations they can be in.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{ItemProjectionStatus, OperationResolution};

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";
const NEW_KEY: [u8; 32] = [41; 32];

/// Two shared Vaults with two Items each. `bank` has a file.
fn server(holds: Holds) -> Arc<TestServer> {
    let server = TestServer::new();
    for vault_id in [HOME, WORK] {
        server.add_vault(vault_id, holds);
    }
    server.add_item(HOME, "bank", &login("Bank"));
    server.add_item(HOME, "mail", &login("Mail"));
    server.add_item(WORK, "wiki", &login("Wiki"));
    server.add_item(WORK, "chat", &login("Chat"));
    server.add_file("bank");
    server
}

async fn device() -> TestRuntime {
    TestRuntime::start(&server(Holds::AsOwner)).await
}

fn confirmed(titles: &[&str]) -> Vec<(String, ItemProjectionStatus)> {
    let status = ItemProjectionStatus::Authoritative;
    titles
        .iter()
        .map(|title| ((*title).to_owned(), status))
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Work {
    Create,
    Edit,
    Favorite,
    Move,
    Import,
}

const EVERY_WORK: [Work; 5] = [
    Work::Create,
    Work::Edit,
    Work::Favorite,
    Work::Move,
    Work::Import,
];

impl Work {
    async fn accept(self, device: &TestRuntime) -> Accepted {
        let request = match self {
            Self::Create => create(HOME, "Offline"),
            Self::Edit => device.edit("bank", "Offline"),
            Self::Favorite => favorite("bank"),
            Self::Move => move_item("bank", WORK),
            Self::Import => import(HOME, &["Offline", "Offline too"]),
        };
        device.accept(request).await
    }

    /// Whether exactly this work happened on the Server, once.
    fn assert_happened_once(self, server: &TestServer) {
        let contents = server.contents();
        let saying = |title: &str| {
            let title = format!("\"{title}\"");
            let items = contents.values();
            items.filter(|content| content.contains(&title)).count()
        };
        let state = server.state();
        let bank = state.items.iter().find(|item| item.id == "bank").unwrap();
        let (offline, all) = match self {
            Self::Create => (1, 5),
            Self::Edit => (1, 4),
            Self::Import => (1, 6),
            Self::Favorite | Self::Move => (0, 4),
        };
        assert_eq!(saying("Offline"), offline, "{self:?}");
        assert_eq!(contents.len(), all, "{self:?}");
        assert_eq!(bank.favorite, self == Self::Favorite, "{self:?}");
        assert_eq!(bank.vault_id == WORK, self == Self::Move, "{self:?}");
        assert_eq!(state.effects.len(), 1, "{self:?}");
    }
}

#[tokio::test]
async fn the_first_sync_brings_every_page() {
    let server = server(Holds::AsMember);
    server.state().page_size = 1;

    let device = TestRuntime::start(&server).await;

    assert_eq!(
        device.titles(),
        confirmed(&["Bank", "Chat", "Mail", "Wiki"])
    );
    assert_eq!(device.vault_ids(), [HOME, WORK]);
    assert_eq!(
        device.item("bank").unwrap().attachments[0].name,
        "notes.txt"
    );
}

#[tokio::test]
async fn changes_of_other_devices_arrive_while_the_app_is_open() {
    let device = device().await;

    device.server.edit_item("mail", &login("Mail, changed"));
    device.server.add_item(WORK, "new", &login("New"));
    device.settle().await;

    assert_eq!(
        device.titles(),
        confirmed(&["Bank", "Chat", "Mail, changed", "New", "Wiki"])
    );
    assert_eq!(device.server.state().refreshes, 1);
}

#[tokio::test]
async fn a_change_made_offline_is_shown_at_once_and_arrives_later() {
    for work in EVERY_WORK {
        let device = device().await;
        device.server.state().offline = true;

        let accepted = work.accept(&device).await;
        assert_eq!(
            device.resolution(&accepted.operation_id),
            OperationResolution::Pending
        );
        if work != Work::Import {
            let shown = device.item(&accepted.item_ids[0]).unwrap();
            assert_eq!(shown.status, ItemProjectionStatus::Pending, "{work:?}");
        }
        // Another start of the app in between, still without a network.
        let device = device.crash_and_restart().await;
        device.unlock().await;
        device.server.change(|state| state.offline = false);
        device.wait_a_while().await;

        assert!(!device.has_pending_work(), "{work:?}");
        work.assert_happened_once(&device.server);
        for item_id in &accepted.item_ids {
            let shown = device.item(item_id).unwrap();
            assert_eq!(shown.status, ItemProjectionStatus::Authoritative);
        }
    }
}

#[tokio::test]
async fn a_lost_reply_never_repeats_a_change() {
    for work in EVERY_WORK {
        for lost in 1..4 {
            let device = device().await;
            device.server.state().lose_replies = lost;

            let accepted = work.accept(&device).await;
            device.wait_a_while().await;

            work.assert_happened_once(&device.server);
            assert_eq!(
                device.resolution(&accepted.operation_id),
                OperationResolution::Applied
            );
        }
    }
}

/// The power goes out after every possible number of writes. Whatever the Device had accepted
/// arrives after the next start, and it arrives once.
#[tokio::test]
async fn accepted_work_survives_a_crash_between_any_two_writes() {
    // An Import ends with a refresh. It joins once a refresh is one write.
    for work in [Work::Create, Work::Edit, Work::Favorite, Work::Move] {
        for writes in 0.. {
            assert!(writes < 200, "the work never settles");
            let device = device().await;
            device.disk.stop_after(writes);
            let accepted = tokio::select! {
                biased;
                accepted = work.accept(&device) => Some(accepted),
                () = device.settle() => None,
            };
            device.settle().await;
            let finished = !device.disk.is_stopped();

            let device = device.crash_and_restart().await;
            device.unlock().await;
            device.deliver().await;

            if accepted.is_some() {
                work.assert_happened_once(&device.server);
            } else {
                assert!(device.server.state().effects.is_empty());
            }
            if finished {
                break;
            }
        }
    }
}

#[tokio::test]
async fn two_tabs_that_save_at_the_same_time_both_succeed() {
    let first = device().await;
    let second = first.another_tab().await;
    first.server.state().offline = true;

    let (one, two) = tokio::join!(
        first.accept(create(HOME, "First")),
        second.accept(create(HOME, "Second"))
    );
    let three = second.accept(second.edit("mail", "Mail, changed")).await;
    let four = first.accept(favorite("wiki")).await;
    first.server.change(|state| state.offline = false);
    first.wait_a_while().await;

    let contents = first.server.contents();
    assert!(contents[&one.item_ids[0]].contains("First"));
    assert!(contents[&two.item_ids[0]].contains("Second"));
    assert!(contents["mail"].contains("Mail, changed"));
    let mut effects = first.server.state().effects.clone();
    effects.sort();
    let mut accepted = [one, two, three, four].map(|accepted| accepted.operation_id);
    accepted.sort();
    assert_eq!(effects, accepted);
}

#[tokio::test]
async fn a_new_vault_key_does_not_lose_work_that_was_made_offline() {
    for holds in [Holds::AsOwner, Holds::AsMember] {
        for work in EVERY_WORK {
            let device = TestRuntime::start(&server(holds)).await;
            device.server.state().offline = true;
            let accepted = work.accept(&device).await;
            for vault_id in [HOME, WORK] {
                device.server.replace_key(vault_id, NEW_KEY);
            }

            device.server.change(|state| state.offline = false);
            device.wait_a_while().await;

            work.assert_happened_once(&device.server);
            assert_eq!(
                device.resolution(&accepted.operation_id),
                OperationResolution::Applied,
                "{holds:?} {work:?}"
            );
            let titles = device.titles();
            assert!(
                titles
                    .iter()
                    .all(|(_, status)| *status == ItemProjectionStatus::Authoritative),
                "{titles:?}"
            );
        }
    }
}

/// A Member gets the wrapped key from the Server as it is, so the Server could name any key.
#[tokio::test]
async fn nothing_is_sent_under_a_key_that_the_device_cannot_confirm() {
    const CHOSEN: [u8; 32] = [99; 32];
    type Change = fn(&mut ServerState);
    let changes: [Change; 3] = [
        // The Items stay as they are and do not open.
        |_| {},
        // They open and say something else.
        |state| state.reseal_items(&CHOSEN, |_| login("Made up")),
        // There is nothing to compare.
        |state| state.items.clear(),
    ];
    for (index, change) in changes.into_iter().enumerate() {
        for work in [Work::Create, Work::Edit, Work::Import] {
            if index == 2 && work == Work::Edit {
                // Without the Item this is an ordinary refusal.
                continue;
            }
            let device = TestRuntime::start(&server(Holds::AsMember)).await;
            device.server.state().offline = true;
            let accepted = work.accept(&device).await;

            device.server.change(|state| {
                change(state);
                state.hand_out_key(HOME, CHOSEN);
                state.offline = false;
            });
            device.wait_a_while().await;

            assert_eq!(
                device.resolution(&accepted.operation_id),
                OperationResolution::Rejected
            );
            let writes = device.server.writes();
            assert!(!writes.is_empty(), "{work:?}");
            assert!(writes.iter().all(|(id, _)| *id == accepted.operation_id));
            // The content stays on the Device, also through a restart.
            let device = device.crash_and_restart().await;
            device.unlock().await;
            let shown = device.item(&accepted.item_ids[0]);
            let shown = shown.unwrap_or_else(|| panic!("{work:?} is gone: {:?}", device.titles()));
            assert_eq!(title(&shown.data), "Offline");
            assert_eq!(shown.status, ItemProjectionStatus::Failed);
        }
    }
}

#[tokio::test]
async fn a_hidden_vault_leaves_nothing_readable_and_its_work_still_arrives() {
    let device = device().await;
    let ciphertext_of = |item_id: &str| {
        let state = device.server.state();
        let item = state.items.iter().find(|item| item.id == item_id);
        item.unwrap().encrypted_data.clone()
    };
    let hidden = [ciphertext_of("wiki"), ciphertext_of("chat")];
    device.server.state().offline = true;
    let accepted = device.accept(create(WORK, "Offline")).await;

    device.server.hide_vaults(&[WORK]);
    device.server.change(|state| {
        state.offline = false;
        state.writes_fail = true;
    });
    device.wait_a_while().await;

    assert_eq!(device.vault_ids(), [HOME]);
    assert_eq!(device.titles(), confirmed(&["Bank", "Mail"]));
    let stored = device.disk.stored().await;
    let wrapped_key = device.server.state().vaults[1].wrapped_key.clone();
    let wrapped_key = serde_json::to_string(&wrapped_key).unwrap();
    assert!(!stored.contains(&wrapped_key.replace('\\', "\\\\")));
    assert!(!stored.contains(&format!("Vault {WORK}")));
    assert!(!hidden.iter().any(|content| stored.contains(content)));

    device.server.change(|state| state.writes_fail = false);
    device.wait_a_while().await;
    assert!(device.server.contents()[&accepted.item_ids[0]].contains("Offline"));
    assert_eq!(device.titles(), confirmed(&["Bank", "Mail"]));
}

#[tokio::test]
async fn a_vault_without_access_disappears() {
    let device = device().await;

    device.server.revoke_access(WORK);
    device.settle().await;

    assert_eq!(device.vault_ids(), [HOME]);
    assert_eq!(device.titles(), confirmed(&["Bank", "Mail"]));
    let device = device.crash_and_restart().await;
    device.unlock().await;
    assert_eq!(device.titles(), confirmed(&["Bank", "Mail"]));
}

#[tokio::test]
async fn nothing_that_a_person_wrote_is_stored_in_clear() {
    let device = device().await;
    device.server.state().offline = true;
    for work in EVERY_WORK {
        if work != Work::Favorite && work != Work::Move {
            work.accept(&device).await;
        }
    }
    device.accept(favorite("mail")).await;
    device.accept(move_item("wiki", HOME)).await;

    let waiting = device.disk.stored().await;
    device.server.change(|state| state.offline = false);
    device.wait_a_while().await;
    let sent = device.disk.stored().await;

    for stored in [waiting, sent] {
        for secret in [
            "Bank",
            "Mail",
            "Wiki",
            "Chat",
            "Offline",
            "secret",
            "notes.txt",
        ] {
            assert!(!stored.contains(secret), "{secret} is stored in clear");
        }
    }
}

#[tokio::test]
async fn a_locked_account_keeps_its_work_and_shows_nothing() {
    let device = device().await;
    device.server.state().offline = true;
    let accepted = device.accept(create(HOME, "Offline")).await;

    device.lock().await;
    assert_eq!(device.status().access, AccountAccessState::Locked);
    assert!(device.request(create(HOME, "Too late")).await.is_err());

    device.server.change(|state| state.offline = false);
    device.unlock().await;
    device.wait_a_while().await;
    assert_eq!(
        device.resolution(&accepted.operation_id),
        OperationResolution::Applied
    );
    assert_eq!(device.server.contents().len(), 5);
}
