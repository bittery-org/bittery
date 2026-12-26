//! What the local store promises to a person, told as situations they can be in.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{
    replica::{InMemoryReplica, SerializedReplicaExecutor},
    ItemProjectionStatus, OperationResolution,
};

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
            // A star is no change of the Item.
            let is_change = work != Work::Favorite;
            let is_pending = shown.status == ItemProjectionStatus::Pending;
            assert_eq!(is_pending, is_change, "{work:?}");
            assert_eq!(shown.favorite, !is_change, "{work:?}");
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
    for work in EVERY_WORK {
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
    let memory: Arc<dyn SerializedReplicaExecutor> =
        operation_fixtures::PlainReplica::new(InMemoryReplica::default());
    let file = Arc::new(crate::SqliteReplica::open(":memory:").unwrap());
    for (rows, has_no_turns) in [(memory, false), (file, true)] {
        let first = TestRuntime::start_on(&server(Holds::AsOwner), rows).await;
        first
            .disk
            .has_no_turns
            .store(has_no_turns, Ordering::SeqCst);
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
        |state| state.reseal_items(HOME, &CHOSEN, |_| login("Made up")),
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

            let writes = device.server.writes();
            assert!(!writes.is_empty(), "{work:?}");
            assert!(writes.iter().all(|(id, _)| *id == accepted.operation_id));
            // The work waits on the Device, also through a restart.
            let device = device.crash_and_restart().await;
            device.unlock().await;
            assert_eq!(
                device.resolution(&accepted.operation_id),
                OperationResolution::Pending
            );
            if work == Work::Import {
                continue;
            }
            let shown = device.item(&accepted.item_ids[0]);
            let shown = shown.unwrap_or_else(|| panic!("{work:?} is gone: {:?}", device.titles()));
            assert_eq!(title(&shown.data), "Offline");
            assert_eq!(shown.status, ItemProjectionStatus::Pending);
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

/// Ciphertexts are Base64, and enough of it contains every short word now and then. So a word that has such signs
/// on both sides says nothing.
fn is_in_clear(stored: &str, word: &str) -> bool {
    let is_base64 = |sign: Option<char>| {
        sign.is_some_and(|sign| sign.is_ascii_alphanumeric() || "+/".contains(sign))
    };
    stored.match_indices(word).any(|(at, _)| {
        let (before, after) = (&stored[..at], &stored[at + word.len()..]);
        !is_base64(before.chars().next_back()) || !is_base64(after.chars().next())
    })
}

#[test]
fn a_word_in_a_ciphertext_is_not_stored_in_clear() {
    for clear in [
        r#"{"title":"Bank"}"#,
        r#"{\"title\":\"Bank\"}"#,
        "My Bank",
        "Bank",
    ] {
        assert!(is_in_clear(clear, "Bank"), "{clear}");
    }
    assert!(!is_in_clear(
        r#"{"encryptedData":"ECbPkBank4Pwn20c0i+Bank/w=="}"#,
        "Bank"
    ));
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
            assert!(!is_in_clear(&stored, secret), "{secret} is stored in clear");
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

#[tokio::test]
async fn a_vault_comes_back_with_its_items_when_travel_mode_ends() {
    let device = device().await;
    device.server.hide_vaults(&[WORK]);
    device.wait_a_while().await;
    assert_eq!(device.vault_ids(), [HOME]);

    device.server.hide_vaults(&[]);
    device.wait_a_while().await;

    assert_eq!(device.vault_ids(), [HOME, WORK]);
    assert_eq!(
        device.titles(),
        confirmed(&["Bank", "Chat", "Mail", "Wiki"])
    );
}

/// The Server hid a Vault, and this Device cannot ask about it any more. What it knows still holds.
#[tokio::test]
async fn an_unreadable_travel_policy_keeps_the_previous_one() {
    let device = device().await;
    device.server.hide_vaults(&[WORK]);
    device.wait_a_while().await;

    device.server.change(|state| {
        state.travel_policy_unreadable = true;
        state.staying = None;
    });
    device.server.replace_key(HOME, NEW_KEY);
    device.wait_a_while().await;
    let device = device.crash_and_restart().await;
    device.unlock().await;
    assert_eq!(device.vault_ids(), [HOME]);
    assert_eq!(device.titles(), confirmed(&["Bank", "Mail"]));

    device
        .server
        .change(|state| state.travel_policy_unreadable = false);
    device.wait_a_while().await;
    assert_eq!(device.vault_ids(), [HOME, WORK]);
}

/// Everything has to be fetched again, and there is no connection to do it.
#[tokio::test]
async fn everything_works_while_a_refresh_is_waiting() {
    for work in EVERY_WORK {
        let device = device().await;
        device.server.state().offline = true;
        device.server.replace_key(HOME, NEW_KEY);
        let state = device.runtime.require_snapshot(&account()).unwrap();
        device
            .runtime
            .change_account(&changes::AccountScope::from(&state), |state| {
                state.needs_refresh = true;
                Ok(())
            })
            .await
            .unwrap();
        assert_eq!(
            device.titles(),
            confirmed(&["Bank", "Chat", "Mail", "Wiki"])
        );

        work.accept(&device).await;
        device.server.change(|state| state.offline = false);
        device.wait_a_while().await;

        work.assert_happened_once(&device.server);
    }
}

/// An edit that the Server refuses, because another Device changed the Item first.
async fn device_with_a_refused_edit() -> (TestRuntime, Accepted) {
    let device = device().await;
    device.server.state().offline = true;
    let refused = device.accept(device.edit("mail", "Offline")).await;
    device.server.edit_item("mail", &login("Mail, changed"));
    device.server.change(|state| state.offline = false);
    device.wait_a_while().await;
    assert_eq!(
        device.resolution(&refused.operation_id),
        OperationResolution::Rejected
    );
    (device, refused)
}

#[tokio::test]
async fn work_that_could_not_be_saved_stays_until_the_person_lets_it_go() {
    let (device, refused) = device_with_a_refused_edit().await;
    let device = device.crash_and_restart().await;
    device.unlock().await;

    let changes = device.unsaved();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].operation_id, refused.operation_id);
    assert_eq!(changes[0].rejection_code, "item_version_conflict");
    assert_eq!(changes[0].items[0].item_id, "mail");
    assert_eq!(changes[0].items[0].title.as_deref(), Some("Offline"));

    let dismiss = RuntimeRequest::DismissUnsavedChange {
        account_id: account(),
        operation_id: refused.operation_id,
    };
    device.request(dismiss).await.unwrap();
    assert!(device.unsaved().is_empty());
    let device = device.crash_and_restart().await;
    device.unlock().await;
    assert!(device.unsaved().is_empty());
}

#[tokio::test]
async fn work_that_could_not_be_saved_blocks_no_other_change() {
    let (device, refused) = device_with_a_refused_edit().await;

    let edit = device.accept(device.edit("mail", "Second try")).await;
    device.deliver().await;

    assert_eq!(
        device.resolution(&edit.operation_id),
        OperationResolution::Applied
    );
    assert!(device.server.contents()["mail"].contains("Second try"));
    let changes = device.unsaved();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].operation_id, refused.operation_id);
}

#[tokio::test]
async fn work_that_still_waits_cannot_be_let_go() {
    let device = device().await;
    device.server.state().offline = true;
    let accepted = device.accept(create(HOME, "Offline")).await;

    let dismiss = RuntimeRequest::DismissUnsavedChange {
        account_id: account(),
        operation_id: accepted.operation_id.clone(),
    };

    assert!(device.request(dismiss).await.is_err());
    assert!(device.unsaved().is_empty());
    assert!(device.has_pending_work());
}

#[tokio::test]
async fn nothing_about_a_hidden_vault_is_listed() {
    let (device, _) = device_with_a_refused_edit().await;

    device.server.hide_vaults(&[HOME]);
    device.wait_a_while().await;

    assert!(device.unsaved().is_empty());
    assert_eq!(device.status().unsaved_changes, 0);
    device.server.hide_vaults(&[]);
    device.wait_a_while().await;
    assert_eq!(device.unsaved().len(), 1);
    assert_eq!(device.status().unsaved_changes, 1);
}

/// The other tab never hears about the Lock and finds it in the store.
#[tokio::test]
async fn a_tab_that_missed_a_lock_can_no_longer_write() {
    let first = device().await;
    let second = first.another_tab().await;

    first.lock().await;
    let refused = second.request(create(HOME, "Too late")).await;

    assert!(refused.is_err());
    assert_eq!(second.status().access, AccountAccessState::Locked);
    second.wait_a_while().await;
    assert_eq!(second.server.contents().len(), 4);
}

/// The old rows are what proves the new key after the unlock.
#[tokio::test]
async fn a_refresh_of_a_locked_account_keeps_what_waiting_work_needs() {
    for work in EVERY_WORK {
        let device = TestRuntime::start(&server(Holds::AsMember)).await;
        device.server.state().offline = true;
        let accepted = work.accept(&device).await;
        for vault_id in [HOME, WORK] {
            device.server.replace_key(vault_id, NEW_KEY);
        }
        device.lock().await;
        device.server.change(|state| state.offline = false);
        let _ = device.runtime.fetch_here(&account()).await;

        device.unlock().await;
        device.wait_a_while().await;

        work.assert_happened_once(&device.server);
        assert_eq!(
            device.resolution(&accepted.operation_id),
            OperationResolution::Applied,
            "{work:?}"
        );
    }
}

/// The change arrived, its answer did not, and meanwhile the Item is gone.
#[tokio::test]
async fn an_answer_about_an_item_that_is_gone_still_ends_the_work() {
    let device = device().await;
    device.server.state().lose_replies = 1;
    let accepted = device.accept(favorite("mail")).await;
    device.settle().await;
    assert_eq!(device.server.state().effects.len(), 1);
    device
        .server
        .change(|state| state.items.retain(|item| item.id != "mail"));

    device.wait_a_while().await;

    assert!(!device.has_pending_work());
    assert_eq!(
        device.resolution(&accepted.operation_id),
        OperationResolution::Applied
    );
}
