//! Which Vault key a Device trusts, told as situations a person can be in.
use super::test_files::{chosen, Objects};
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{test_fixtures::TEST_VAULT_KEY, CreateVaultType, ItemProjectionStatus};

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";
const NEW_KEY: [u8; 32] = [41; 32];
const OTHER_KEY: [u8; 32] = [42; 32];

/// Two shared Vaults with two Items each. `bank` has a file.
fn server(holds: Holds) -> Arc<TestServer> {
    let server = TestServer::new();
    for (vault_id, items) in [(HOME, ["bank", "mail"]), (WORK, ["wiki", "chat"])] {
        server.add_vault(vault_id, holds);
        for item_id in items {
            server.add_item(vault_id, item_id, &login(item_id));
        }
    }
    server.add_file("bank");
    server
}

async fn member() -> TestRuntime {
    TestRuntime::start(&server(Holds::AsMember)).await
}

/// Somebody replaces the key of `HOME`, and too little of what this Device knows is left to check it.
fn replace_key_after_a_cleanup(server: &TestServer) {
    server.change(|state| {
        state.items.retain(|item| item.id != "mail");
        state.event("item_permanently_deleted", "item", "mail", Some(HOME));
    });
    server.replace_key(HOME, NEW_KEY);
}

/// The Server names this key for the Vault, wrapped for a Member.
fn name_key(state: &mut ServerState, vault_id: &str, key: [u8; 32], version: i32) {
    let mut vaults = state.vaults.iter_mut();
    let vault = vaults.find(|vault| vault.id == vault_id).unwrap();
    vault.holds = Holds::AsMember;
    vault.key = key;
    vault.key_version = version;
    vault.wrapped_key = wrapped_vault_key(Holds::AsMember, vault_id, &key, version);
    state.event("vault_key_rotated", "vault_key", vault_id, Some(vault_id));
}

async fn confirm(device: &TestRuntime, vault_id: &str, key_id: String) -> Result<(), RuntimeError> {
    let request = RuntimeRequest::ConfirmVaultKey {
        account_id: account(),
        vault_id: vault_id.into(),
        key_id,
    };
    device.request(request).await?;
    device.settle().await;
    Ok(())
}

async fn confirm_shown(device: &TestRuntime, vault_id: &str) {
    let shown = device.unconfirmed_key(vault_id);
    let shown = shown.expect("the person is asked");
    confirm(device, vault_id, shown).await.unwrap();
    assert_eq!(device.unconfirmed_key(vault_id), None);
}

/// Whether the person is asked about the key, and whether something can be saved. Always the opposite.
async fn is_confirmed(device: &TestRuntime, vault_id: &str) -> bool {
    let saved = device.try_accept(create(vault_id, "Another one")).await;
    match (device.unconfirmed_key(vault_id), saved) {
        (None, Ok(_)) => true,
        (Some(_), Err(error)) => {
            assert_eq!(error.code, RuntimeErrorCode::VaultKeyUnconfirmed);
            false
        }
        (asked, saved) => panic!("asked {asked:?}, saved {saved:?}"),
    }
}

#[tokio::test]
async fn a_new_item_waits_until_the_replaced_key_is_confirmed() {
    let works = [
        create(HOME, "Offline"),
        import(HOME, &["Offline"]),
        move_item("wiki", HOME),
    ];
    for work in works {
        let device = member().await;
        device.server.state().offline = true;
        let accepted = device.accept(work).await;
        replace_key_after_a_cleanup(&device.server);
        device.server.change(|state| state.offline = false);
        device.wait_a_while().await;

        let device = device.crash_and_restart().await;
        device.unlock().await;
        device.wait_a_while().await;
        assert!(device.has_pending_work());
        // Only what was sealed under the old key was ever sent, and the Server refused it.
        let sent = device.server.writes();
        assert!(sent.iter().all(|(id, _)| *id == accepted.operation_id));
        assert!(device.server.state().effects.is_empty());

        confirm_shown(&device, HOME).await;
        device.deliver().await;

        assert_eq!(device.server.state().effects.len(), 1);
        let contents = device.server.contents();
        assert!(contents.contains_key(&accepted.item_ids[0]));
        let shown = device.item(&accepted.item_ids[0]).unwrap();
        assert_eq!(shown.vault_id, HOME);
        assert_eq!(shown.status, ItemProjectionStatus::Authoritative);
    }
}

#[tokio::test]
async fn a_vault_can_be_read_but_not_written_until_its_key_is_confirmed() {
    let device = member().await;
    replace_key_after_a_cleanup(&device.server);
    device.settle().await;
    let storage = Arc::new(Objects::default());
    device
        .runtime
        .install_object_storage(Arc::new(storage.clone()));

    let shown: Vec<_> = device
        .titles()
        .into_iter()
        .map(|(title, _)| title)
        .collect();
    assert_eq!(shown, ["bank", "chat", "wiki"]);
    assert_eq!(
        device.item("bank").unwrap().attachments[0].name,
        "notes.txt"
    );
    let refused = [
        create(HOME, "New"),
        device.edit("bank", "Edited"),
        import(HOME, &["Imported"]),
        move_item("wiki", HOME),
        upload("bank", b"text"),
        RuntimeRequest::RenameAttachment {
            account_id: account(),
            attachment_id: "file".into(),
            name: "renamed.txt".into(),
            vault_id: None,
        },
    ];
    for request in refused {
        let label = crate::protocol::answers::type_of(&request);
        let error = device.request_with(request, chosen(b"text")).await;
        let error = error.unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::VaultKeyUnconfirmed, "{label}");
    }
    assert!(device.server.writes().is_empty());
    assert_eq!(storage.uploads.load(Ordering::SeqCst), 0);

    // Nothing of this is sealed under the key of that Vault.
    device.accept(favorite("bank")).await;
    device.accept(create(WORK, "New")).await;
    device.deliver().await;
    device.accept(move_item("bank", WORK)).await;
    device.deliver().await;
    assert_eq!(device.server.state().effects.len(), 3);

    confirm_shown(&device, HOME).await;
    assert!(is_confirmed(&device, HOME).await);
}

/// What a new key says about one Item that the Device had.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Now {
    Same,
    Gone,
    Edited,
    Different,
}

#[tokio::test]
async fn a_new_key_is_confirmed_by_enough_items_that_stayed_the_same() {
    use Now::*;
    let cases: [(&[Now], bool); 10] = [
        (&[Same, Same], true),
        (&[Same, Same, Same, Edited], true),
        (&[Same, Same, Gone, Edited], true),
        (&[Same, Same, Gone, Edited, Edited], false),
        (&[Same, Gone, Gone, Edited], false),
        (&[Same, Same, Same, Different], false),
        (&[Edited, Edited], false),
        (&[Same, Gone], false),
        (&[Same], false),
        (&[], false),
    ];
    for (items, expected) in cases {
        let server = TestServer::new();
        server.add_vault(HOME, Holds::AsMember);
        let id = |index: usize| format!("item-{index}");
        for index in 0..items.len() {
            server.add_item(HOME, &id(index), &login(&id(index)));
        }
        let device = TestRuntime::start(&server).await;

        let now = |item_id: &str| items[(0..items.len()).find(|i| id(*i) == item_id).unwrap()];
        server.change(|state| {
            state.items.retain(|item| now(&item.id) != Gone);
            for item in state
                .items
                .iter_mut()
                .filter(|item| now(&item.id) == Edited)
            {
                item.version += 1;
                item.encryption_version = item.version;
            }
            state.reseal_items(HOME, &NEW_KEY, |item| match now(&item.id) {
                Same => login(&item.id),
                _ => login("Something else"),
            });
            state.hand_out_key(HOME, NEW_KEY);
        });
        device.settle().await;

        assert_eq!(is_confirmed(&device, HOME).await, expected, "{items:?}");
    }
}

#[tokio::test]
async fn items_that_went_away_earlier_still_count() {
    for one_by_one in [true, false] {
        let server = server(Holds::AsMember);
        for index in 0..3 {
            server.add_item(HOME, &format!("old-{index}"), &login("Old"));
        }
        let device = TestRuntime::start(&server).await;
        server.change(|state| {
            state.items.retain(|item| !item.id.starts_with("old-"));
            if one_by_one {
                for index in 0..3 {
                    let id = format!("old-{index}");
                    state.event("item_permanently_deleted", "item", &id, Some(HOME));
                }
            } else {
                // The Device was away for so long that it has to load everything again.
                let cursor = state.last_event();
                state.forgotten_cursors.push(cursor);
            }
        });
        server.hint();
        device.settle().await;
        assert!(device.item("old-0").is_none());

        server.replace_key(HOME, NEW_KEY);
        device.settle().await;
        assert!(!is_confirmed(&device, HOME).await, "{one_by_one}");

        // What the Vault has when the person confirms is what counts from then on.
        confirm_shown(&device, HOME).await;
        server.replace_key(HOME, OTHER_KEY);
        device.settle().await;
        assert!(is_confirmed(&device, HOME).await, "{one_by_one}");
    }
}

/// The answer to a change without content comes before the refresh that brings the new key.
#[tokio::test]
async fn an_item_under_a_newer_key_is_still_there_to_compare() {
    let device = member().await;
    device.server.state().stalled = Some("/favorite".into());
    device.accept(favorite("bank")).await;
    device.settle().await;
    device.server.replace_key(HOME, NEW_KEY);
    device.server.change(|state| state.stalled = None);
    device.deliver().await;

    assert!(device.item("bank").unwrap().favorite);
    assert!(is_confirmed(&device, HOME).await);
}

/// The changes come in pages, and the new key is behind the first one.
#[tokio::test]
async fn a_device_that_was_away_for_long_compares_only_what_it_had() {
    let device = member().await;
    device.server.state().offline = true;
    for index in 0..100 {
        let id = format!("new-{index:02}");
        device.server.add_item(HOME, &id, &login(&id));
    }
    device.server.replace_key(HOME, NEW_KEY);
    device.server.change(|state| state.offline = false);
    device.wait_a_while().await;

    assert!(device.item("new-99").is_some());
    assert!(is_confirmed(&device, HOME).await);
}

/// Nobody else can wrap a key under the master unlock key of this person.
#[tokio::test]
async fn a_key_of_ones_own_proves_itself_unless_it_is_an_older_one() {
    let device = TestRuntime::start(&server(Holds::AsOwner)).await;
    let first = device.server.state().vaults[0].wrapped_key.clone();
    device.server.change(|state| {
        state.items.clear();
        state.hand_out_key(HOME, NEW_KEY);
    });
    device.settle().await;
    assert!(is_confirmed(&device, HOME).await);
    device.deliver().await;

    device.server.change(|state| {
        let vault = &mut state.vaults[0];
        (vault.wrapped_key, vault.key, vault.key_version) = (first, TEST_VAULT_KEY, 1);
        state.event("vault_key_rotated", "vault_key", HOME, Some(HOME));
    });
    device.settle().await;
    assert!(!is_confirmed(&device, HOME).await);
}

/// The Items of an unconfirmed key prove nothing about the next one.
#[tokio::test]
async fn a_later_key_is_compared_with_the_last_confirmed_one() {
    let device = member().await;
    let first = device.server.state().vaults[0].wrapped_key.clone();
    device.server.change(|state| {
        state.reseal_items(HOME, &OTHER_KEY, |_| login("Made up"));
        state.hand_out_key(HOME, OTHER_KEY);
    });
    device.settle().await;
    assert!(!is_confirmed(&device, HOME).await);

    device.server.replace_key(HOME, NEW_KEY);
    device.settle().await;
    assert!(!is_confirmed(&device, HOME).await);

    device.server.change(|state| {
        let vault = &mut state.vaults[0];
        (vault.wrapped_key, vault.key, vault.key_version) = (first, TEST_VAULT_KEY, 1);
        state.reseal_items(HOME, &TEST_VAULT_KEY, |item| login(&item.id));
        state.event("vault_key_rotated", "vault_key", HOME, Some(HOME));
    });
    device.settle().await;
    assert!(is_confirmed(&device, HOME).await);
}

/// A wrapped key belongs to one Vault and one version of its key, whatever the Server says about it.
#[tokio::test]
async fn a_wrapped_key_opens_neither_for_another_vault_nor_under_another_version() {
    type Change = fn(&mut ServerState);
    let changes: [Change; 2] = [
        |state| state.vaults[0].key_version = 2,
        |state| state.vaults[0].wrapped_key = state.vaults[1].wrapped_key.clone(),
    ];
    for change in changes {
        let device = TestRuntime::start(&server(Holds::AsMember)).await;
        assert!(is_confirmed(&device, HOME).await);
        device.deliver().await;
        let sent = device.server.writes().len();
        device.server.change(|state| {
            change(state);
            state.event("vault_key_rotated", "vault_key", HOME, Some(HOME));
        });
        device.settle().await;
        assert!(device.try_accept(create(HOME, "Secret")).await.is_err());
        assert_eq!(device.server.writes().len(), sent);
    }
}

#[tokio::test]
async fn a_vault_that_comes_back_is_compared_with_the_key_it_had() {
    for by_travel_mode in [true, false] {
        for (key, version, expected) in [
            (None, 1, true),
            (Some(OTHER_KEY), 1, false),
            (Some(OTHER_KEY), 2, false),
        ] {
            let device = member().await;
            let vault = device.server.state().vaults[1].clone();
            if by_travel_mode {
                device.server.hide_vaults(&[WORK]);
            } else {
                device.server.revoke_access(WORK);
            }
            device.settle().await;
            assert_eq!(device.vault_ids(), [HOME]);
            let device = device.crash_and_restart().await;
            device.unlock().await;

            if by_travel_mode {
                device.server.hide_vaults(&[]);
            } else {
                device.server.change(|state| state.vaults.push(vault));
            }
            device.server.change(|state| {
                if let Some(key) = key {
                    // Every Item says the same, but the Device no longer has them.
                    state.reseal_items(WORK, &key, |item| login(&item.id));
                    name_key(state, WORK, key, version);
                }
                state.event("vault_member_added", "vault", WORK, Some(WORK));
            });
            device.wait_a_while().await;

            assert_eq!(device.vault_ids(), [HOME, WORK]);
            let label = format!("travel {by_travel_mode}, version {version}");
            assert_eq!(is_confirmed(&device, WORK).await, expected, "{label}");
        }
    }
}

/// The key is wrapped anew for a person who is added again.
#[tokio::test]
async fn somebody_who_is_added_again_goes_on_after_confirming_the_key() {
    for noticed in [true, false] {
        let device = member().await;
        let vault = device.server.state().vaults[1].clone();
        device.server.revoke_access(WORK);
        if noticed {
            device.settle().await;
            assert_eq!(device.vault_ids(), [HOME]);
        }
        device.server.change(|state| {
            state.vaults.push(vault);
            name_key(state, WORK, TEST_VAULT_KEY, 1);
        });
        device.settle().await;

        // The Device that missed it still has the key to compare.
        assert_eq!(is_confirmed(&device, WORK).await, !noticed);
        if noticed {
            confirm_shown(&device, WORK).await;
            assert!(is_confirmed(&device, WORK).await);
        }
    }
}

async fn create_vault(device: &TestRuntime) -> String {
    let request = RuntimeRequest::CreateVault {
        account_id: account(),
        name: "Family".into(),
        vault_type: CreateVaultType::Shared,
        icon: "home".into(),
        short_form: None,
        color: None,
    };
    let answer = device.request(request).await.unwrap();
    let RuntimeResponse::VaultCreationAccepted { vault_id, .. } = answer else {
        panic!("expected acceptance, got {answer:?}")
    };
    device.settle().await;
    vault_id
}

#[tokio::test]
async fn a_new_vault_is_there_at_once_and_takes_items() {
    let device = member().await;
    device.server.state().stalled = Some("sync/bootstrap".into());
    let vault_id = create_vault(&device).await;

    assert!(device.vault_ids().contains(&vault_id));
    device.server.change(|state| state.stalled = None);
    let accepted = device.accept(create(&vault_id, "First")).await;
    device.deliver().await;

    assert!(device.server.contents()[&accepted.item_ids[0]].contains("First"));
    assert!(is_confirmed(&device, &vault_id).await);
}

#[tokio::test]
async fn a_new_vault_keeps_the_key_that_was_made_here() {
    for reply_is_lost in [true, false] {
        let device = member().await;
        device.server.change(|state| {
            state.stalled = Some("sync/".into());
            state.lose_replies = usize::from(reply_is_lost);
        });
        let vault_id = create_vault(&device).await;
        device.server.change(|state| {
            name_key(state, &vault_id, OTHER_KEY, 1);
            state.stalled = None;
        });
        device.wait_a_while().await;

        assert!(!device.has_pending_work());
        assert!(!is_confirmed(&device, &vault_id).await, "{reply_is_lost}");
    }
}

/// The target Vault was away for one refresh and came back with another key of the same version.
#[tokio::test]
async fn a_repeated_move_goes_only_to_the_key_the_person_moved_to() {
    let device = member().await;
    device.server.state().writes_fail = true;
    let accepted = device.accept(move_item("bank", WORK)).await;
    let vault = device.server.state().vaults[1].clone();
    device.server.revoke_access(WORK);
    device.settle().await;
    device.server.change(|state| {
        state.vaults.push(vault);
        state.reseal_items(WORK, &OTHER_KEY, |item| login(&item.id));
        name_key(state, WORK, OTHER_KEY, 1);
    });
    device.settle().await;
    // Somebody edits the Item, so the Move has to be repeated for what it says now.
    device.server.edit_item("bank", &login("bank, edited"));
    device.server.change(|state| state.writes_fail = false);
    device.wait_a_while().await;

    let sent = device.server.writes();
    assert!(sent.iter().all(|(id, _)| *id == accepted.operation_id));
    assert!(device.server.state().effects.is_empty());
    assert_eq!(device.item("bank").unwrap().vault_id, HOME);
}

#[tokio::test]
async fn only_the_key_that_the_person_was_shown_is_confirmed() {
    let device = member().await;
    replace_key_after_a_cleanup(&device.server);
    device.settle().await;
    let shown = device.unconfirmed_key(HOME).unwrap();
    device.server.replace_key(HOME, OTHER_KEY);
    device.settle().await;

    assert!(confirm(&device, HOME, shown).await.is_err());

    assert!(!is_confirmed(&device, HOME).await);
}

/// Nothing can be compared before the unlock, so the old Items wait for it.
#[tokio::test]
async fn a_key_that_is_replaced_while_the_account_is_locked_is_compared_after_the_unlock() {
    let device = member().await;
    device.server.state().offline = true;
    device.server.replace_key(HOME, NEW_KEY);
    device.lock().await;
    device.server.change(|state| state.offline = false);
    let account_id = account();
    let refresh = device.runtime.fetch_here(&account_id);
    let _ = refresh.await;

    device.unlock().await;
    device.wait_a_while().await;

    assert!(is_confirmed(&device, HOME).await);
}

/// Makes the Vault the person's own, with a key that anybody can wrap for them.
fn name_a_foreign_key(state: &mut ServerState, vault_id: &str) {
    let vault = state.vault_mut(vault_id);
    (vault.role, vault.shared) = ("owner", false);
    vault.others.clear();
    let version = vault.key_version;
    name_key(state, vault_id, OTHER_KEY, version);
}

/// Nothing that this person writes is sealed under this key, or wrapped for anybody.
async fn takes_nothing(device: &TestRuntime, vault_id: &str) {
    let writes = device.server.writes().len();
    assert!(!is_confirmed(device, vault_id).await);
    for request in [import(vault_id, &["Imported"]), move_item("wiki", vault_id)] {
        let error = device.try_accept(request).await.unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::VaultKeyUnconfirmed);
    }
    device.settle().await;
    assert_eq!(device.server.writes().len(), writes);
    let reason = crate::UnconfirmedKeyReason::NotMadeByYou;
    assert_eq!(
        device.shown_vault(vault_id).unconfirmed_key_reason,
        Some(reason)
    );
}

#[tokio::test]
async fn an_own_vault_with_a_key_of_somebody_else_takes_nothing_on_a_new_device() {
    for named_as_shared in [false, true] {
        let server = server(Holds::AsMember);
        server.change(|state| {
            name_a_foreign_key(state, HOME);
            if named_as_shared {
                let vault = state.vault_mut(HOME);
                vault.shared = true;
                vault.others.push(ServerMember {
                    id: "user-invented".into(),
                    name: "Invented".into(),
                    role: "admin",
                });
            }
        });
        let device = TestRuntime::start(&server).await;
        takes_nothing(&device, HOME).await;
        // Somebody else owns this one, so its key can only come from them.
        assert!(is_confirmed(&device, WORK).await);
    }
}

#[tokio::test]
async fn a_vault_that_appears_later_with_a_key_of_somebody_else_takes_nothing() {
    let device = member().await;
    device.server.add_vault("vault-new", Holds::AsMember);
    device
        .server
        .change(|state| name_a_foreign_key(state, "vault-new"));
    device.settle().await;

    takes_nothing(&device, "vault-new").await;
}

/// The Server says for a moment that the Vault belongs to somebody else.
#[tokio::test]
async fn a_key_that_was_seen_before_does_not_count_in_an_own_vault() {
    let device = member().await;
    assert!(is_confirmed(&device, HOME).await);
    device.deliver().await;
    device.server.change(|state| {
        let vault = state.vault_mut(HOME);
        (vault.role, vault.shared) = ("owner", false);
        vault.others.clear();
        state.event("vault_updated", "vault", HOME, Some(HOME));
    });
    device.settle().await;

    takes_nothing(&device, HOME).await;
}

/// Whoever manages the Vault with its owner may replace the key, and wraps it for them.
#[tokio::test]
async fn an_owner_is_not_asked_about_a_key_that_opens_the_same_items() {
    let server = server(Holds::AsOwner);
    let device = TestRuntime::start(&server).await;
    device.server.change(|state| {
        state.reseal_items(HOME, &NEW_KEY, |item| login(&item.id));
        name_key(state, HOME, NEW_KEY, 2);
    });
    device.settle().await;
    assert!(is_confirmed(&device, HOME).await);
}

/// The honest case: the owner left, and this person has the Vault now.
#[tokio::test]
async fn somebody_who_took_a_vault_over_is_asked_once() {
    let device = member().await;
    device.server.change(|state| {
        let vault = state.vault_mut(HOME);
        vault.role = "owner";
        vault.others.clear();
        state.event("vault_updated", "vault", HOME, Some(HOME));
    });
    device.settle().await;
    confirm_shown(&device, HOME).await;
    assert!(is_confirmed(&device, HOME).await);

    let device = device.crash_and_restart().await;
    device.unlock().await;
    device.settle().await;
    assert!(is_confirmed(&device, HOME).await);

    // A yes is about one key.
    device
        .server
        .change(|state| name_a_foreign_key(state, HOME));
    device.settle().await;
    assert!(!is_confirmed(&device, HOME).await);
}

/// Nobody confirms the new key, so the change would wait for ever.
#[tokio::test]
async fn a_change_that_waits_for_a_key_can_be_saved_elsewhere_or_let_go() {
    for saves in [true, false] {
        let server = TestServer::new();
        server.add_vault("home", Holds::AsOwner);
        server.add_vault("shared", Holds::AsMember);
        server.add_item("shared", "door", &login("Door"));
        let device = TestRuntime::start(&server).await;
        server.state().offline = true;
        let work = device.accept(device.edit("door", "Door, mine")).await;
        device.accept(device.edit("door", "Door, mine again")).await;
        server.replace_key("shared", [41; 32]);
        server.state().offline = false;
        device.wait_a_while().await;
        assert!(device.unconfirmed_key("shared").is_some());

        let waiting = device.unsaved();
        assert_eq!(waiting.len(), 1);
        assert_eq!(waiting[0].operation_id, work.operation_id);
        assert_eq!(waiting[0].rejection_code, "vault_key_unconfirmed");
        assert_eq!(device.status().unsaved_changes, 1);

        let operation_id = work.operation_id.clone();
        let account_id = account();
        let decision = if saves {
            RuntimeRequest::SaveUnsavedChange {
                account_id,
                operation_id,
                vault_id: "home".into(),
            }
        } else {
            RuntimeRequest::DismissUnsavedChange {
                account_id,
                operation_id,
            }
        };
        device.request(decision).await.unwrap();
        device.wait_a_while().await;

        assert!(device.unsaved().is_empty() && !device.has_pending_work());
        let titles = device.titles().into_iter();
        let titles: Vec<_> = titles.map(|(title, _)| title).collect();
        assert_eq!(titles.contains(&"Door, mine again".into()), saves);
        assert!(titles.contains(&"Door".into()));
        assert!(device.unconfirmed_key("shared").is_some());
    }
}

/// How many Items there were is not kept on a journey, so a few of them prove nothing afterwards.
#[tokio::test]
async fn a_key_that_somebody_replaces_after_a_journey_is_asked_about() {
    for own in [false, true] {
        let holds = match own {
            true => Holds::AsOwner,
            false => Holds::AsMember,
        };
        let server = server(holds);
        for index in 0..8 {
            server.add_item(WORK, &format!("old-{index}"), &login("Old"));
        }
        let device = TestRuntime::start(&server).await;
        server.hide_vaults(&[WORK]);
        device.settle().await;
        assert_eq!(device.vault_ids(), [HOME]);

        server.hide_vaults(&[]);
        server.change(|state| state.items.retain(|item| !item.id.starts_with("old-")));
        device.wait_a_while().await;
        assert_eq!(device.vault_ids(), [HOME, WORK]);
        assert!(is_confirmed(&device, WORK).await);
        device.deliver().await;

        server.replace_key(WORK, NEW_KEY);
        device.settle().await;
        assert_eq!(is_confirmed(&device, WORK).await, own);
        if !own {
            confirm_shown(&device, WORK).await;
            assert!(is_confirmed(&device, WORK).await);
        }
    }
}

const SHOP: &str = "https://shop.example";

fn at_the_shop(title: &str, password: &str) -> crate::ItemDraft {
    let mut draft = login(title);
    if let crate::ItemDraft::Login(login) = &mut draft {
        login.url = Some(SHOP.into());
        login.password = Some(password.into());
    }
    draft
}

async fn offered(device: &TestRuntime) -> Vec<String> {
    let address = SHOP.into();
    let found = device.request(RuntimeRequest::FindLogins { address }).await;
    let Ok(RuntimeResponse::LoginsFound { logins }) = found else {
        panic!("expected logins, got {found:?}")
    };
    logins.logins.into_iter().map(|it| it.item_id).collect()
}

async fn fill(device: &TestRuntime, item_id: &str) -> Result<String, RuntimeErrorCode> {
    let request = RuntimeRequest::FillIn {
        account_id: account(),
        item_id: item_id.into(),
        address: SHOP.into(),
        wanted: vec![crate::protocol::PageValue::Password],
        is_foreign: true,
        place: None,
    };
    match device.request(request).await {
        Ok(RuntimeResponse::FilledIn { values, .. }) => Ok(values[0].text.clone()),
        Err(error) => Err(error.code),
        other => panic!("expected values, got {other:?}"),
    }
}

/// Whoever makes up a key can make up Items for it.
#[tokio::test]
async fn a_vault_keeps_its_items_until_its_new_key_is_confirmed() {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_item(HOME, "shop", &at_the_shop("Shop", "mine"));
    server.add_item(HOME, "mail", &login("Mail"));
    server.add_vault(WORK, Holds::AsOwner);
    server.add_item(WORK, "wiki", &login("Wiki"));
    let device = TestRuntime::start(&server).await;
    server.change(|state| {
        state.reseal_items(HOME, &OTHER_KEY, |_| at_the_shop("Made up", "forged"));
        name_a_foreign_key(state, HOME);
    });
    server.add_item(HOME, "new", &at_the_shop("Made up", "forged"));
    let titles = |device: &TestRuntime| {
        let titles = device.titles().into_iter();
        titles.map(|(title, _)| title).collect::<Vec<_>>()
    };
    device.settle().await;
    assert_eq!(titles(&device), ["Mail", "Shop", "Wiki"]);
    takes_nothing(&device, HOME).await;

    // A change in the Vault, a restart and one more key do not bring them either.
    server.edit_item("mail", &at_the_shop("Made up", "forged"));
    device.settle().await;
    let device = device.crash_and_restart().await;
    device.unlock().await;
    device.wait_a_while().await;
    server.change(|state| {
        state.reseal_items(HOME, &NEW_KEY, |_| at_the_shop("Made up", "forged"));
        name_key(state, HOME, NEW_KEY, 2);
    });
    device.wait_a_while().await;
    assert_eq!(titles(&device), ["Mail", "Shop", "Wiki"]);
    assert!(device.unreadable().is_empty());
    assert!(offered(&device).await.is_empty());
    assert_eq!(
        fill(&device, "shop").await,
        Err(RuntimeErrorCode::VaultKeyUnconfirmed)
    );

    confirm_shown(&device, HOME).await;
    assert_eq!(titles(&device), ["Made up", "Made up", "Made up", "Wiki"]);
    assert_eq!(offered(&device).await.len(), 3);
}

#[tokio::test]
async fn nothing_of_a_new_vault_goes_into_a_page_until_its_key_is_confirmed() {
    let device = member().await;
    device.server.add_vault("vault-new", Holds::AsMember);
    device
        .server
        .change(|state| name_a_foreign_key(state, "vault-new"));
    let mut shop = at_the_shop("Shop", "forged");
    if let crate::ItemDraft::Login(login) = &mut shop {
        login.passkeys = vec![serde_json::from_value(serde_json::json!({
            "credentialId": "AQ", "rpId": "shop.example", "rpName": "Shop",
            "userHandle": "AQ", "userName": "user", "userDisplayName": "User",
            "privateKey": "", "publicKey": "", "algorithm": -7, "signCount": 0,
            "transports": [], "createdAt": "2026-01-01T00:00:00Z",
        }))
        .unwrap()];
    }
    device.server.add_item("vault-new", "shop", &shop);
    device.settle().await;
    let passkeys = async || {
        let answer = device.runtime.find_passkeys(SHOP, None, &[]).outcome;
        let Ok(RuntimeResponse::PasskeyChoices { choices }) = answer else {
            panic!("expected passkeys")
        };
        choices.len()
    };

    assert!(device.item("shop").is_some());
    assert!(offered(&device).await.is_empty());
    assert_eq!(passkeys().await, 0);
    assert_eq!(
        fill(&device, "shop").await,
        Err(RuntimeErrorCode::VaultKeyUnconfirmed)
    );

    confirm_shown(&device, "vault-new").await;
    assert_eq!(offered(&device).await, ["shop"]);
    assert_eq!(passkeys().await, 1);
    assert_eq!(fill(&device, "shop").await, Ok("forged".into()));
}

/// The person goes on with what they had, and nothing of their own work goes away while they are asked.
#[tokio::test]
async fn work_that_the_server_took_stays_in_view_while_a_key_is_not_confirmed() {
    let device = member().await;
    device.server.state().lose_replies = 1;
    device.accept(device.edit("bank", "Bank, mine")).await;
    device.settle().await;
    assert_eq!(device.server.state().effects.len(), 1);
    replace_key_after_a_cleanup(&device.server);
    device.wait_a_while().await;
    assert!(device.unconfirmed_key(HOME).is_some());
    let shown = |item_id: &str| device.item(item_id).map(|item| title(&item.data));
    assert_eq!(shown("bank").as_deref(), Some("Bank, mine"));
    assert!(!device.has_pending_work() && device.unsaved().is_empty());

    device.accept(favorite("bank")).await;
    device.deliver().await;
    assert!(device.item("bank").unwrap().favorite);
    device.accept(trash("bank")).await;
    device.deliver().await;
    assert!(device.item("bank").unwrap().deleted_at.is_some());
    assert!(!device.has_pending_work() && device.unsaved().is_empty());
    assert_eq!(shown("bank").as_deref(), Some("Bank, mine"));

    confirm_shown(&device, HOME).await;
    let bank = device.item("bank").unwrap();
    assert!(bank.favorite && bank.deleted_at.is_some());
    assert_eq!(title(&bank.data), "Bank, mine");
    assert!(device.unsaved().is_empty());
}
