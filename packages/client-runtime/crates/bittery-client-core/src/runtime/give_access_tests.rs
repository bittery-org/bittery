//! Giving Vaults to people, and which key of theirs is used for it.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::{
    protocol::TeamPageMember,
    server_contract::{TeamRole, VaultRole},
    test_fixtures::{other_key_pair, own_key_pair, TEST_VAULT_KEY},
    KeyWords, NamedVaultAccess, VaultAccess,
};
use bittery_crypto_core::{decrypt_vault_key_for_member, VaultKeyWrapContext};

const NEW_KEY: [u8; 32] = [42; 32];

/// The own Vaults `a` and `b`, with Karla and Jonas in the Team.
async fn device() -> TestRuntime {
    let server = TestServer::new();
    for vault in ["a", "b"] {
        server.add_vault(vault, Holds::AsOwner);
        server.state().vault_mut(vault).shared = true;
    }
    server.add_person("karla");
    server.add_person("jonas");
    TestRuntime::start(&server).await
}

fn access(vault_id: &str) -> VaultAccess {
    VaultAccess {
        vault_id: vault_id.into(),
        role: VaultRole::Member,
    }
}

fn give(people: &[&str], vaults: &[&str]) -> RuntimeRequest {
    RuntimeRequest::GiveAccess {
        account_id: account(),
        user_ids: people.iter().map(|id| id.to_string()).collect(),
        vaults: vaults.iter().map(|id| access(id)).collect(),
    }
}

/// What did not work, by Vault and person.
async fn refused(
    device: &TestRuntime,
    request: RuntimeRequest,
) -> Vec<(String, String, RuntimeErrorCode)> {
    let RuntimeResponse::AccessGiven { results } = device.request(request).await.unwrap() else {
        panic!("the answer names every pair")
    };
    let refused = results
        .into_iter()
        .filter_map(|it| Some((it.vault_id, it.user_id, it.refused?)));
    refused.collect()
}

fn no(vault: &str, person: &str, code: RuntimeErrorCode) -> (String, String, RuntimeErrorCode) {
    (vault.into(), person.into(), code)
}

/// The key that a person has now, opened with their own private key.
fn key_of(device: &TestRuntime, vault_id: &str, person: &str) -> Vec<u8> {
    let mut state = device.server.state();
    let version = state.vault_mut(vault_id).key_version as u64;
    let wrapped = &state.team.given[&(vault_id.to_owned(), person.to_owned())];
    let context = VaultKeyWrapContext::new(vault_id, person, version);
    let key = decrypt_vault_key_for_member(wrapped, &other_key_pair().private_key, &context);
    key.unwrap().to_vec()
}

fn puts(device: &TestRuntime) -> usize {
    let state = device.server.state();
    let is_given = |it: &&Received| it.method == "PUT" && it.path.contains("/members/");
    state.received.iter().filter(is_given).count()
}

#[tokio::test]
async fn a_person_gets_twelve_vaults_and_the_answer_names_the_refused_one() {
    let server = TestServer::new();
    let names: Vec<String> = (1..=12).map(|number| format!("vault-{number}")).collect();
    for vault in &names {
        server.add_vault(vault, Holds::AsOwner);
        server.state().vault_mut(vault).shared = true;
    }
    server.add_person("karla");
    server.state().team.refuses = Some("vault-7".into());
    let device = TestRuntime::start(&server).await;
    let vaults: Vec<&str> = names.iter().map(String::as_str).collect();
    let request = give(&["karla"], &vaults);

    let missing = refused(&device, request.clone()).await;

    assert_eq!(
        missing,
        [no("vault-7", "karla", RuntimeErrorCode::AccessDenied)]
    );
    assert_eq!(device.members("vault-12"), ["User One", "KARLA"]);
    assert_eq!(device.members("vault-7"), ["User One"]);
    assert_eq!(key_of(&device, "vault-3", "karla"), TEST_VAULT_KEY);

    // The same request once more gives only what is missing.
    server.state().team.refuses = None;
    assert_eq!(refused(&device, request).await, []);
    assert_eq!(server.state().team.given.len(), 12);
}

#[tokio::test]
async fn a_personal_vault_is_shared_first_but_only_for_somebody_who_can_get_it() {
    let device = device().await;
    device.server.add_vault("own", Holds::AsOwner);
    device.settle().await;
    let is_shared = || device.server.state().vault_mut("own").shared;

    let missing = refused(&device, give(&["stranger"], &["own"])).await;
    assert_eq!(
        missing,
        [no("own", "stranger", RuntimeErrorCode::AuthorityMissing)]
    );
    assert!(!is_shared());

    assert_eq!(
        refused(&device, give(&["karla", "jonas"], &["own"])).await,
        []
    );
    assert!(is_shared());
    assert_eq!(device.members("own"), ["User One", "KARLA", "JONAS"]);
}

#[tokio::test]
async fn a_vault_that_was_just_created_can_be_given_at_once() {
    let device = device().await;
    let create = RuntimeRequest::CreateVault {
        account_id: account(),
        name: "New".into(),
        vault_type: crate::CreateVaultType::Shared,
        icon: "vault".into(),
        short_form: None,
        color: None,
    };
    let RuntimeResponse::VaultCreationAccepted { vault_id, .. } =
        device.request(create).await.unwrap()
    else {
        panic!("the Vault is created")
    };
    let picture = RuntimeRequest::SetVaultImage {
        account_id: account(),
        vault_id: vault_id.clone(),
        image: "AP8K".into(),
    };
    let answer = device.request(picture).await;
    assert!(matches!(answer, Ok(RuntimeResponse::VaultChanged { .. })));
    assert_eq!(refused(&device, give(&["karla"], &[&vault_id])).await, []);
    assert_eq!(device.members(&vault_id), ["User One", "KARLA"]);
}

#[tokio::test]
async fn after_a_lost_connection_the_request_can_be_repeated() {
    let device = device().await;
    let request = give(&["karla", "jonas"], &["a", "b"]);
    // The first one arrives, and nobody hears of it.
    device.server.state().lose_file_replies = 1;

    let missing = refused(&device, request.clone()).await;

    let offline = RuntimeErrorCode::ConnectionRequired;
    let pairs = [
        ("a", "karla"),
        ("a", "jonas"),
        ("b", "karla"),
        ("b", "jonas"),
    ];
    assert_eq!(
        missing,
        pairs.map(|(vault, person)| no(vault, person, offline))
    );
    assert_eq!(puts(&device), 1);
    assert_eq!(refused(&device, request).await, []);
    assert_eq!(device.server.state().team.given.len(), 4);
}

#[tokio::test]
async fn a_second_key_for_a_person_is_refused() {
    let device = device().await;
    assert_eq!(refused(&device, give(&["karla"], &["a"])).await, []);
    device
        .server
        .set_public_key("karla", &own_key_pair().public_key);
    let device = device.crash_and_restart().await;
    device.unlock().await;

    let missing = refused(&device, give(&["karla", "jonas"], &["b"])).await;

    let changed = RuntimeErrorCode::RecipientKeyChanged;
    assert_eq!(missing, [no("b", "karla", changed)]);
    assert_eq!(device.members("b"), ["User One", "JONAS"]);
}

/// Signing in with everything brings a new sign-in. The people whom this Device knows stay the same.
#[tokio::test]
async fn the_first_key_of_a_person_counts_after_a_full_sign_in() {
    let device = device().await;
    let shown = words(&device, Some("karla")).await.unwrap();
    let sign_out = RuntimeRequest::SignOut {
        account_id: account(),
    };
    device.request(sign_out).await.unwrap();
    device.request(full_sign_in(PASSWORD)).await.unwrap();
    device
        .server
        .set_public_key("karla", &own_key_pair().public_key);

    let missing = refused(&device, give(&["karla", "jonas"], &["a"])).await;

    let changed = RuntimeErrorCode::RecipientKeyChanged;
    assert_eq!(missing, [no("a", "karla", changed)]);
    assert_eq!(words(&device, Some("karla")).await.unwrap(), shown);
}

/// One tab stops at every place where it waits, and the other one goes on meanwhile.
#[tokio::test]
async fn two_tabs_remember_the_keys_of_both_people() {
    for steps in 0..12 {
        let first = device().await;
        let second = first.another_tab().await;
        first.server.steps.hold_one_after(steps);
        let ask = |person: &str| RuntimeRequest::ReadKeyWords {
            account_id: account(),
            user_id: Some(person.into()),
        };
        let karla = first.begin(ask("karla"), None);
        first.settle().await;
        let jonas = second.begin(ask("jonas"), None);
        second.settle().await;
        first.server.steps.go_on();
        karla.await.unwrap().unwrap();
        jonas.await.unwrap().unwrap();

        for person in ["karla", "jonas"] {
            let other = &own_key_pair().public_key;
            first.server.set_public_key(person, other);
        }
        let missing = refused(&first, give(&["karla", "jonas"], &["a"])).await;
        let changed = RuntimeErrorCode::RecipientKeyChanged;
        let both = [no("a", "karla", changed), no("a", "jonas", changed)];
        assert_eq!(missing, both, "after {steps} steps");
    }
}

#[tokio::test]
async fn whoever_has_a_vault_already_keeps_their_role() {
    let device = device().await;
    device.server.slip_in("a", "karla");
    device.server.state().vault_mut("a").others[0].role = "read-only";
    assert_eq!(refused(&device, give(&["karla"], &["a"])).await, []);
    let state = device.server.state();
    assert!(state.team.given.is_empty());
    let karla = &state.vaults[0].others[0];
    assert_eq!((karla.id.as_str(), karla.role), ("karla", "read-only"));
}

#[tokio::test]
async fn a_conflict_at_the_server_is_no_access() {
    let device = device().await;
    device.server.state().team.conflicts = 1;
    let request = give(&["karla", "jonas"], &["a"]);
    let missing = refused(&device, request.clone()).await;
    let refusal = RuntimeErrorCode::AuthenticationUnavailable;
    assert_eq!(missing, [no("a", "karla", refusal)]);
    assert_eq!(device.members("a"), ["User One", "JONAS"]);
    assert_eq!(refused(&device, request).await, []);
    assert_eq!(device.members("a"), ["User One", "JONAS", "KARLA"]);
}

fn replace_key(vault_id: &str) -> RuntimeRequest {
    RuntimeRequest::ReplaceVaultKey {
        account_id: account(),
        vault_id: vault_id.into(),
        accepted_unreadable: 0,
    }
}

/// Karla leaves both Vaults. Nora is in both of them, and no list has shown her yet.
#[tokio::test]
async fn a_new_key_waits_until_the_list_has_shown_everybody() {
    let device = device().await;
    let request = give(&["karla", "jonas"], &["a", "b"]);
    assert_eq!(refused(&device, request).await, []);
    device.server.state().team.given.clear();
    device.server.add_person("nora");
    for vault in ["a", "b"] {
        device.server.slip_in(vault, "nora");
    }

    let remove = RuntimeRequest::RemoveTeamMember {
        account_id: account(),
        team_id: "team-1".into(),
        user_id: "karla".into(),
        lock_account: false,
    };
    let answer = device.request(remove).await.unwrap();

    let expected = RuntimeResponse::MemberRemoved {
        vault_ids_due: vec!["a".into(), "b".into()],
        vaults_due_for_others: 0,
        members_changed: true,
    };
    assert_eq!(answer, expected);
    assert!(device.server.state().team.given.is_empty());

    // Now the person can see her, and decides to replace the key.
    assert_eq!(device.members("b"), ["User One", "JONAS", "NORA"]);
    device.request(replace_key("b")).await.unwrap();
    let new_key = device.server.state().vault_mut("b").key;
    assert_ne!(new_key, TEST_VAULT_KEY);
    for person in ["jonas", "nora"] {
        assert_eq!(key_of(&device, "b", person), new_key);
    }
}

#[tokio::test]
async fn replacing_a_key_says_when_somebody_is_new_in_the_list() {
    let device = device().await;
    device.server.add_person("nora");
    device.server.slip_in("a", "nora");
    let refused = device.request(replace_key("a")).await.unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::VaultMembersChanged);
    assert!(device.server.state().team.given.is_empty());
    assert_eq!(device.members("a"), ["User One", "NORA"]);
}

async fn words(device: &TestRuntime, user_id: Option<&str>) -> Result<KeyWords, RuntimeErrorCode> {
    let request = RuntimeRequest::ReadKeyWords {
        account_id: account(),
        user_id: user_id.map(str::to_owned),
    };
    match device.request(request).await {
        Ok(RuntimeResponse::KeyWordsRead { words }) => Ok(words),
        Ok(other) => panic!("expected words, got {other:?}"),
        Err(error) => Err(error.code),
    }
}

/// The Server fills a page with up to 4 MiB. That happens where many people wait for many Vaults.
#[tokio::test]
async fn a_page_of_people_may_be_as_large_as_the_server_makes_it() {
    let device = device().await;
    for number in 0..97 {
        device.server.add_person(&format!("person-{number}"));
    }
    let wish = serde_json::json!({ "vaultId": "a", "role": "member" });
    for person in &mut device.server.state().team.people {
        person.waits_for = vec![wish.clone(); 700];
    }
    assert_eq!(refused(&device, give(&["karla"], &["a"])).await, []);
}

#[tokio::test]
async fn both_sides_see_the_same_eight_words() {
    let device = device().await;
    let own = words(&device, None).await.unwrap();
    assert_eq!((own.en.len(), own.de.len()), (8, 8));
    assert_ne!(own.en, own.de);
    // Whoever has this private key is Karla for the others, who know only the public one.
    let public_key = &own_key_pair().public_key;
    device.server.set_public_key("karla", public_key);
    assert_eq!(words(&device, Some("karla")).await.unwrap(), own);
    assert_ne!(words(&device, Some("jonas")).await.unwrap(), own);
    assert_eq!(words(&device, Some(USER)).await.unwrap(), own);
    let stranger = words(&device, Some("stranger")).await;
    assert_eq!(stranger, Err(RuntimeErrorCode::AuthorityMissing));
}

/// Otherwise somebody could compare one key and share with another.
#[tokio::test]
async fn the_key_whose_words_were_shown_is_the_one_that_is_used() {
    let device = device().await;
    let shown = words(&device, Some("karla")).await.unwrap();
    device
        .server
        .set_public_key("karla", &own_key_pair().public_key);
    let changed = RuntimeErrorCode::RecipientKeyChanged;
    let missing = refused(&device, give(&["karla"], &["a"])).await;
    assert_eq!(missing, [no("a", "karla", changed)]);

    device.server.state().offline = true;
    assert_eq!(words(&device, Some("karla")).await.unwrap(), shown);
    let offline = RuntimeErrorCode::ConnectionRequired;
    assert_eq!(words(&device, Some("jonas")).await, Err(offline));
    device.lock().await;
    let locked = RuntimeErrorCode::AuthenticationRequired;
    assert_eq!(words(&device, Some("karla")).await, Err(locked));
}

#[tokio::test]
async fn a_person_gets_the_key_that_the_vault_has_now() {
    let device = device().await;
    device.server.state().stalled = Some("/sync/".into());
    device.server.replace_key("a", NEW_KEY);
    let giving = device.begin(give(&["karla"], &["a"]), None);
    device.settle().await;
    assert_eq!(puts(&device), 1, "the old key was refused");
    device.server.change(|state| state.stalled = None);
    giving.await.unwrap().unwrap();
    assert_eq!(key_of(&device, "a", "karla"), NEW_KEY);
}

#[tokio::test]
async fn an_unconfirmed_vault_key_is_given_to_nobody() {
    let device = device().await;
    device.server.add_vault("team", Holds::AsMember);
    device.server.state().vault_mut("team").role = "admin";
    device.settle().await;
    device.server.replace_key("team", NEW_KEY);
    device.settle().await;
    let key_id = device.unconfirmed_key("team").unwrap();

    let missing = refused(&device, give(&["karla"], &["team"])).await;
    let unconfirmed = RuntimeErrorCode::VaultKeyUnconfirmed;
    assert_eq!(missing, [no("team", "karla", unconfirmed)]);

    let confirm = RuntimeRequest::ConfirmVaultKey {
        account_id: account(),
        vault_id: "team".into(),
        key_id,
    };
    device.request(confirm).await.unwrap();
    assert_eq!(refused(&device, give(&["karla"], &["team"])).await, []);
    assert_eq!(key_of(&device, "team", "karla"), NEW_KEY);
}

/// Everybody in the Team who waits for something, as the page shows them.
async fn waiting(device: &TestRuntime) -> Vec<TeamPageMember> {
    let request = RuntimeRequest::ReadTeamAdmin {
        account_id: account(),
    };
    let RuntimeResponse::TeamAdmin { admin } = device.request(request).await.unwrap() else {
        panic!("expected the Team")
    };
    let mut people = admin.members;
    people.retain(|person| !person.waiting_vaults.is_empty());
    people
}

fn named(vault_id: &str, role: VaultRole) -> NamedVaultAccess {
    NamedVaultAccess {
        vault_id: vault_id.into(),
        name: format!("Vault {vault_id}"),
        role,
    }
}

fn invite(vaults: Vec<VaultAccess>) -> RuntimeRequest {
    RuntimeRequest::CreateTeamInvitation {
        account_id: account(),
        team_id: "team-1".into(),
        email: "Nora@Example.com".into(),
        role: TeamRole::Member,
        vaults,
    }
}

#[tokio::test]
async fn invited_vaults_wait_until_a_person_gives_them() {
    let device = device().await;
    device.server.add_vault("own", Holds::AsOwner);
    device.settle().await;
    let read_only = VaultAccess {
        role: VaultRole::ReadOnly,
        ..access("own")
    };
    let sent = device.request(invite(vec![access("a"), read_only])).await;
    assert!(matches!(
        sent.unwrap(),
        RuntimeResponse::TeamInvitationCreated { .. }
    ));
    assert!(device.server.state().vault_mut("own").shared);
    assert_eq!(waiting(&device).await, []);

    device.server.join("nora");
    device.wait_a_while().await;

    let nora = waiting(&device).await.remove(0);
    assert_eq!((&*nora.name, &*nora.email), ("NORA", "nora@example.com"));
    let expected = [
        named("a", VaultRole::Member),
        named("own", VaultRole::ReadOnly),
    ];
    assert_eq!(nora.waiting_vaults, expected);
    assert_eq!(puts(&device), 0, "nothing is given by itself");

    assert_eq!(refused(&device, give(&["nora"], &["a"])).await, []);
    let dismiss = RuntimeRequest::DismissWaitingVault {
        account_id: account(),
        vault_id: "own".into(),
        user_id: "nora".into(),
    };
    device.request(dismiss).await.unwrap();
    assert_eq!(waiting(&device).await, []);
}

#[tokio::test]
async fn a_vault_that_travel_mode_hides_is_not_named_and_stays_in_the_invitation() {
    let device = device().await;
    let both = vec![access("a"), access("b")];
    device.request(invite(both)).await.unwrap();
    device.server.hide_vaults(&["b"]);
    device.settle().await;
    let page = RuntimeRequest::ReadTeamPage {
        account_id: account(),
    };
    let RuntimeResponse::TeamPage { page } = device.request(page).await.unwrap() else {
        panic!("expected the Team")
    };
    assert_eq!(page.invitations[0].vaults, [named("a", VaultRole::Member)]);

    let set = RuntimeRequest::SetTeamInvitationVaults {
        account_id: account(),
        team_id: "team-1".into(),
        invitation_id: "nora".into(),
        vaults: Vec::new(),
    };
    device.request(set).await.unwrap();
    device.server.join("nora");
    assert_eq!(waiting(&device).await, []);
    let hidden = refused(&device, give(&["nora"], &["b"])).await;
    let missing = RuntimeErrorCode::AuthorityMissing;
    assert_eq!(hidden, [no("b", "nora", missing)]);

    device.server.hide_vaults(&[]);
    device.settle().await;
    let nora = waiting(&device).await.remove(0);
    assert_eq!(nora.waiting_vaults, [named("b", VaultRole::Member)]);
}

#[tokio::test]
async fn a_member_becomes_an_admin_of_the_team_and_a_member_again() {
    let device = device().await;
    for role in [TeamRole::Admin, TeamRole::Member] {
        let request = RuntimeRequest::UpdateTeamMemberRole {
            account_id: account(),
            team_id: "team-1".into(),
            user_id: "karla".into(),
            role,
        };
        device.request(request).await.unwrap();
        let page = RuntimeRequest::ReadTeamAdmin {
            account_id: account(),
        };
        let RuntimeResponse::TeamAdmin { admin } = device.request(page).await.unwrap() else {
            panic!("expected the Team")
        };
        let karla = &admin.members[0];
        assert_eq!(karla.role, role);
    }
}

#[tokio::test]
async fn whoever_is_locked_out_stands_on_the_team_page_until_they_are_let_in_again() {
    let device = device().await;
    let locked = || async {
        let page = RuntimeRequest::ReadTeamPage {
            account_id: account(),
        };
        let RuntimeResponse::TeamPage { page } = device.request(page).await.unwrap() else {
            panic!("expected the Team")
        };
        let locked = page.locked_accounts.into_iter();
        let locked: Vec<_> = locked.map(|it| (it.user_id, it.locked_by)).collect();
        locked
    };
    let remove = |user_id: &str, lock_account| RuntimeRequest::RemoveTeamMember {
        account_id: account(),
        team_id: "team-1".into(),
        user_id: user_id.into(),
        lock_account,
    };
    device.request(remove("jonas", false)).await.unwrap();
    assert_eq!(locked().await, []);

    device.request(remove("karla", true)).await.unwrap();
    assert_eq!(locked().await, [("karla".into(), "User One".into())]);

    let unlock = RuntimeRequest::UnlockAccount {
        account_id: account(),
        team_id: "team-1".into(),
        user_id: "karla".into(),
    };
    device.request(unlock).await.unwrap();
    assert_eq!(locked().await, []);
}
