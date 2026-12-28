use super::{test_runtime::*, test_server::*, *};
use crate::{protocol::PageValue, BrowserAction, BrowserAnswer, BrowserPage};

#[tokio::test]
async fn approved_browser_fills_only_matching_fields_offline_until_lock() {
    let server = TestServer::new();
    server.add_vault("home", Holds::AsOwner);
    let mut item = login("Bank");
    if let crate::ItemDraft::Login(data) = &mut item {
        data.url = Some("https://bank.example/sign-in".into());
    }
    server.add_item("home", "bank", &item);
    let device = TestRuntime::start(&server).await;
    device.server.state().offline = true;
    let core = &device.runtime;
    let grant = core
        .approve_browser(&[account()], PersonProof::MasterPassword(PASSWORD.into()))
        .await
        .unwrap();
    let token = core.connect_browser(grant).await.unwrap();
    let allowed = core.browser_access(&token).await.unwrap();
    assert!(!core
        .browser_access(&"another".to_string().into())
        .await
        .unwrap()
        .approved());
    let ask = |origin: &str, action| {
        core.browser_action(
            &allowed,
            account(),
            BrowserPage {
                tab_id: 1,
                frame_id: 0,
                document_id: "doc".into(),
                origin: origin.into(),
            },
            action,
            None,
            RequestCancellation::new(),
        )
    };
    let bank = "https://bank.example";
    let BrowserAnswer::Rows { rows: logins, .. } = ask(
        bank,
        BrowserAction::Browse {
            query: None,
            vault_id: None,
            include: None,
            category: None,
        },
    )
    .await
    .unwrap() else {
        panic!()
    };
    assert_eq!(logins.len(), 1);
    let list = serde_json::to_string(&logins).unwrap();
    assert!(!list.contains("secret"));
    let details = ask(
        bank,
        BrowserAction::Details {
            guard: logins[0].guard.clone(),
        },
    )
    .await
    .unwrap();
    assert!(!serde_json::to_string(&details).unwrap().contains("secret"));
    let fill = BrowserAction::FillFields {
        shown_origin: "https://bank.example".into(),
        confirmed_for: None,
        place: None,
        guard: logins[0].guard.clone(),
        wanted: vec![PageValue::Password],
    };
    for elsewhere in [
        "https://other.bank.example",
        "https://bank.example:8443",
        "http://bank.example",
        "https://bank.example/path",
    ] {
        assert!(ask(elsewhere, fill.clone()).await.is_err());
    }
    let BrowserAnswer::FilledIn { values, .. } = ask(bank, fill.clone()).await.unwrap() else {
        panic!()
    };
    assert_eq!(values.len(), 1);
    assert_eq!(values[0].text, "secret");
    assert!(core.release_browser_answer(&allowed, &account(), fill.selected_item(), |valid| valid));
    core.lock_everything().await.unwrap();
    assert!(!core.release_browser_answer(&allowed, &account(), fill.selected_item(), |valid| valid));
    assert!(ask(bank, fill.clone()).await.is_err());
    device.unlock().await;
    assert!(ask(bank, fill).await.is_err());
    assert_eq!(
        core.browser_accounts(&core.browser_access(&token).await.unwrap())[0].account_id,
        account()
    );
    let latest = core.browser_access(&token).await.unwrap();
    core.forget_browsers().await.unwrap();
    assert!(!core.browser_still_open(&latest, &account()));
    assert!(!core.browser_access(&token).await.unwrap().approved());
}

#[tokio::test]
async fn an_approval_covers_only_the_accounts_shown_and_ends_on_sign_out() {
    let first = TestServer::new();
    let other = TestServer::new();
    let device = TestRuntime::start_with_two_accounts(&first, &other).await;
    let core = &device.runtime;
    let id = account();
    let approve = || {
        core.approve_browser(
            std::slice::from_ref(&id),
            PersonProof::MasterPassword(PASSWORD.into()),
        )
    };
    let grant = approve().await.unwrap();
    device.disk.fail_once_after(0);
    assert!(core.connect_browser(grant).await.is_err());
    let profile = core
        .connect_browser(approve().await.unwrap())
        .await
        .unwrap();
    let allowed = core.browser_access(&profile).await.unwrap();
    let shown = core.browser_accounts(&allowed);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].account_id, account());
    assert!(shown[0].label.is_some());
    assert!(!core.browser_still_open(&allowed, &other_account()));
    let both = core
        .approve_browser(
            &[account(), other_account()],
            PersonProof::MasterPassword(PASSWORD.into()),
        )
        .await
        .unwrap();
    let both = core.approve_profile(both, Some(&profile)).await.unwrap();
    assert!(both == profile);
    let both = core.browser_access(&both).await.unwrap();
    let choices = core.browser_accounts(&both);
    assert_eq!(choices.len(), 2);
    assert!(choices.iter().all(|choice| choice.label.is_some()));
    core.lock_everything().await.unwrap();
    assert!(core.browser_accounts(&both).is_empty());
    assert_eq!(
        core.browser_access(&profile)
            .await
            .unwrap()
            .locked_accounts(),
        &[account(), other_account()]
    );
    device
        .request(RuntimeRequest::SignOut {
            account_id: account(),
        })
        .await
        .unwrap();
    assert_eq!(
        core.browser_access(&profile)
            .await
            .unwrap()
            .locked_accounts(),
        &[other_account()]
    );
    assert!(!core.browser_still_open(&allowed, &account()));
}

#[tokio::test]
async fn offline_browser_writes_are_desktop_operations_even_after_a_lost_reply() {
    let server = TestServer::new();
    server.add_vault("private", Holds::AsOwner);
    let device = TestRuntime::start(&server).await;
    let core = &device.runtime;
    let proof = PersonProof::MasterPassword(PASSWORD.into());
    let token = core
        .connect_browser(core.approve_browser(&[account()], proof).await.unwrap())
        .await
        .unwrap();
    let access = core.browser_access(&token).await.unwrap();
    server.state().offline = true;
    let page = BrowserPage {
        tab_id: 1,
        frame_id: 0,
        document_id: "doc".into(),
        origin: "https://shop.example".into(),
    };
    let act = |action, cancel| {
        core.browser_action(&access, account(), page.clone(), action, None, cancel)
    };
    for (number, password) in ["new", "changed"].into_iter().enumerate() {
        let user_name = "shopper".to_string();
        let password = crate::SecretString::from(password);
        let offer = BrowserAction::SavePlaces {
            submitted_origin: page.origin.clone(),
            user_name: user_name.clone(),
            password: password.clone(),
        };
        let BrowserAnswer::Places { places, .. } =
            act(offer, RequestCancellation::new()).await.unwrap()
        else {
            panic!()
        };
        let place = places[0].clone();
        assert_eq!(place.guard.is_some(), number == 1);
        let save = match place.guard {
            Some(guard) => BrowserAction::ChangePassword { guard, password },
            None => BrowserAction::CreateLogin {
                automatic: false,
                vault_id: place.vault_id,
                data: Box::new(crate::protocol::EditableLoginItemData::from(
                    &crate::LoginItemData {
                        title: place.title,
                        username: Some(user_name),
                        password: Some(password.to_string()),
                        url: Some(page.origin.clone()),
                        ..Default::default()
                    },
                )),
            },
        };
        let cancel = RequestCancellation::new();
        cancel.cancel();
        assert!(act(save.clone(), cancel).await.is_err());
        if number == 0 {
            let gone = RequestCancellation::new();
            *device.disk.cancel_after_commit.lock().unwrap() = Some(gone.clone());
            assert!(act(save, gone).await.is_err());
        } else {
            assert!(matches!(
                act(save, RequestCancellation::new()).await,
                Ok(BrowserAnswer::Accepted { .. })
            ));
        }
        device.settle().await;
        assert_eq!(device.items().len(), 1);
        assert!(device.has_pending_work());
        assert!(server.state().effects.is_empty());
    }
    server.state().lose_replies = 1;
    server.state().offline = false;
    device.deliver().await;
    assert_eq!(server.state().items.len(), 1);
    assert_eq!(server.state().effects.len(), 2);
    let other = TestRuntime::start(&server).await;
    let crate::PublicItemDraft::Login(login) = &other.items()[0].data else {
        panic!()
    };
    assert_eq!(login.password.as_deref(), Some("changed"));
}

#[tokio::test]
async fn passkey_creation_does_not_disclose_a_sibling_site_or_an_unapproved_account() {
    use crate::protocol::PasskeyPlace;
    use crate::BrowserPasskey;
    let first = TestServer::new();
    first.add_vault("private", Holds::AsOwner);
    let mut sibling = login("Other site");
    if let crate::ItemDraft::Login(data) = &mut sibling {
        data.url = Some("https://www.shop.example".into());
    }
    first.add_item("private", "sibling", &sibling);
    let other = TestServer::new();
    other.add_vault("other", Holds::AsOwner);
    let device = TestRuntime::start_with_two_accounts(&first, &other).await;
    let passkey = passkeys_tests::wanted(PasskeyPlace::NewLogin {
        vault_id: "other".into(),
    });
    let core = &device.runtime;
    let cancellation = RequestCancellation::new();
    let created =
        core.create_verified_passkey(other_account(), passkey.clone(), false, cancellation, None);
    let RuntimeResponse::PasskeyCreated { created } = created.await.unwrap() else {
        panic!()
    };
    device.settle().await;
    let proof = PersonProof::MasterPassword(PASSWORD.into());
    let grant = core.approve_browser(&[account()], proof).await.unwrap();
    let token = core.connect_browser(grant).await.unwrap();
    let access = core.browser_access(&token).await.unwrap();
    let page = BrowserPage {
        origin: passkey.origin,
        tab_id: 8,
        frame_id: 0,
        document_id: "doc".into(),
    };
    let act = |action| {
        core.browser_action(
            &access,
            account(),
            page.clone(),
            action,
            None,
            RequestCancellation::new(),
        )
    };
    let question = BrowserPasskey::Create {
        challenge: passkey.challenge,
        rp_id: passkey.rp_id,
        must_verify: false,
        rp_name: passkey.rp_name,
        user_id: passkey.user_id,
        user_name: passkey.user_name,
        user_display_name: passkey.user_display_name,
        excluded: vec![created.credential_id],
    };
    let BrowserAnswer::Choices { choices } = act(BrowserAction::Passkeys {
        question: question.clone(),
    })
    .await
    .unwrap() else {
        panic!()
    };
    assert_eq!(choices.len(), 1);
    let choice = choices.into_iter().next().unwrap();
    assert!(choice.place.guard.is_none());
    assert_eq!(choice.account_id, account());
    let answer = act(BrowserAction::ChoosePasskey {
        question,
        choice: Box::new(choice),
    })
    .await
    .unwrap();
    assert!(matches!(answer, BrowserAnswer::Created { .. }));
}

#[tokio::test]
async fn stale_browser_choices_cannot_fill_or_overwrite_a_changed_login() {
    let server = TestServer::new();
    server.add_vault("home", Holds::AsOwner);
    let mut item = login("Bank");
    if let crate::ItemDraft::Login(data) = &mut item {
        data.url = Some("https://bank.example/login".into());
    }
    server.add_item("home", "bank", &item);
    let device = TestRuntime::start(&server).await;
    server.state().offline = true;
    let core = &device.runtime;
    let grant = core
        .approve_browser(&[account()], PersonProof::MasterPassword(PASSWORD.into()))
        .await
        .unwrap();
    let token = core.connect_browser(grant).await.unwrap();
    let allowed = core.browser_access(&token).await.unwrap();
    let act = |action| {
        core.browser_action(
            &allowed,
            account(),
            BrowserPage {
                origin: "https://bank.example".into(),
                tab_id: 5,
                frame_id: 0,
                document_id: "doc".into(),
            },
            action,
            None,
            RequestCancellation::new(),
        )
    };
    let BrowserAnswer::Rows { rows: logins, .. } = act(BrowserAction::Browse {
        query: None,
        vault_id: None,
        include: None,
        category: None,
    })
    .await
    .unwrap() else {
        panic!()
    };
    let BrowserAnswer::Places { places, .. } = act(BrowserAction::SavePlaces {
        submitted_origin: "https://bank.example".into(),
        user_name: "user".into(),
        password: "submitted".into(),
    })
    .await
    .unwrap() else {
        panic!()
    };
    assert!(places[0].guard.is_some());
    if let crate::ItemDraft::Login(data) = &mut item {
        data.password = Some("updated in Desktop".into());
    }
    device.accept(device.edit_to("bank", item)).await;
    device.settle().await;
    let fill = BrowserAction::FillFields {
        shown_origin: "https://bank.example".into(),
        confirmed_for: None,
        place: None,
        guard: logins[0].guard.clone(),
        wanted: vec![PageValue::Password],
    };
    let save = BrowserAction::ChangePassword {
        guard: places[0].guard.clone().unwrap(),
        password: "submitted".into(),
    };
    assert!(!core.release_browser_answer(&allowed, &account(), fill.selected_item(), |valid| valid));
    assert!(
        act(fill).await.is_err(),
        "the original choice must not release the new password"
    );
    assert!(
        act(save).await.is_err(),
        "the save prompt must not overwrite the new password"
    );
}

#[tokio::test]
async fn locking_from_the_browser_ends_a_pending_unlock_of_a_second_account() {
    let first = TestServer::new();
    let device = TestRuntime::start_with_two_accounts(&first, &TestServer::new()).await;
    device
        .request(RuntimeRequest::Lock {
            account_id: account(),
        })
        .await
        .unwrap();
    device.settle().await;
    first.steps.hold_one_after(0);
    let unlock = device.begin(quick_unlock(PASSWORD), None);
    first.steps.reached().await;
    let core = device.runtime.clone();
    let locking = tokio::spawn(async move { core.lock_everything().await });
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    first.steps.go_on();
    locking.await.unwrap().unwrap();
    assert!(unlock.await.unwrap().is_err());
    assert!(device.runtime.unlocked_accounts().is_empty());
}

#[tokio::test]
async fn closing_desktop_forgets_a_kit_even_before_the_first_account() {
    let device = TestRuntime::empty(&TestServer::new()).await;
    device.request(RuntimeRequest::PrepareSignup).await.unwrap();
    assert!(device.runtime.holds_account_setup());
    device.runtime.close_desktop_window().await.unwrap();
    assert!(!device.runtime.holds_account_setup());
}

#[tokio::test]
async fn closing_desktop_cancels_an_unlock_already_under_way() {
    let device = TestRuntime::start(&TestServer::new()).await;
    device.lock().await;
    let steps = &device.server.steps;
    steps.stop_after(0);
    let unlock = device.begin(quick_unlock(PASSWORD), None);
    steps.reached().await;
    let runtime = device.runtime.clone();
    let closing = tokio::spawn(async move { runtime.close_desktop_window().await });
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    steps.go_on();
    closing.await.unwrap().unwrap();
    assert!(unlock.await.unwrap().is_err());
    assert_eq!(device.status().access, AccountAccessState::Locked);
}

#[tokio::test]
async fn closing_the_window_keeps_only_approved_accounts_available_until_lock() {
    let first = TestServer::new();
    let other = TestServer::new();
    let device = TestRuntime::start_with_two_accounts(&first, &other).await;
    let core = &device.runtime;
    let grant = core
        .approve_browser(&[account()], PersonProof::MasterPassword(PASSWORD.into()))
        .await
        .unwrap();
    let token = core.connect_browser(grant).await.unwrap();
    let scope = core.browser_access(&token).await.unwrap();
    core.close_desktop_window().await.unwrap();
    assert!(core.browser_still_open(&scope, &account()));
    assert_eq!(core.unlocked_accounts(), vec![account()]);
    core.lock_everything().await.unwrap();
    assert!(core.unlocked_accounts().is_empty());
}

#[tokio::test]
async fn choosing_a_login_for_a_passkey_does_not_authorize_its_new_vault() {
    let server = TestServer::new();
    server.add_vault("private", Holds::AsOwner);
    server.add_vault("work", Holds::AsOwner);
    let request = passkeys_tests::wanted(passkeys_tests::at_the_shop());
    let mut shop = login("Shop");
    if let crate::ItemDraft::Login(login) = &mut shop {
        login.url = Some(request.origin.clone());
        login.username = Some(request.user_name.clone());
    }
    server.add_item("private", "shop", &shop);
    let device = TestRuntime::start(&server).await;
    let core = &device.runtime;
    let approved = core
        .approve_browser(&[account()], PersonProof::MasterPassword(PASSWORD.into()))
        .await
        .unwrap();
    let token = core.connect_browser(approved).await.unwrap();
    let access = core.browser_access(&token).await.unwrap();
    let page = BrowserPage {
        origin: request.origin,
        tab_id: 7,
        frame_id: 0,
        document_id: "doc".into(),
    };
    let act = |action| {
        core.browser_action(
            &access,
            account(),
            page.clone(),
            action,
            None,
            RequestCancellation::new(),
        )
    };
    let question = crate::BrowserPasskey::Create {
        challenge: request.challenge,
        rp_id: request.rp_id,
        must_verify: false,
        rp_name: request.rp_name,
        user_id: request.user_id,
        user_name: request.user_name,
        user_display_name: request.user_display_name,
        excluded: vec![],
    };
    let BrowserAnswer::Choices { choices } = act(BrowserAction::Passkeys {
        question: question.clone(),
    })
    .await
    .unwrap() else {
        panic!()
    };
    let choice = choices
        .into_iter()
        .find(|it| it.place.guard.is_some())
        .unwrap();
    assert_eq!(choice.place.vault_id, "private");
    device.accept(move_item("shop", "work")).await;
    device.settle().await;
    assert!(act(BrowserAction::ChoosePasskey {
        question,
        choice: Box::new(choice)
    })
    .await
    .is_err());
    let crate::PublicItemDraft::Login(login) = &device.items()[0].data else {
        panic!()
    };
    assert!(login.passkeys.is_empty());
}

#[tokio::test]
async fn opening_a_vault_before_typing_and_matching_the_page_are_separate_choices() {
    let server = TestServer::new();
    server.add_vault("private", Holds::AsOwner);
    server.add_vault("work", Holds::AsOwner);
    let mut shop = login("Shop");
    if let crate::ItemDraft::Login(login) = &mut shop {
        login.url = Some("http://shop.example/login".into());
    }
    server.add_item("private", "shop", &shop);
    for i in 0..15 {
        server.add_item("private", &format!("unrelated-{i}"), &login("Outside"));
    }
    server.add_item("work", "other", &login("Another"));
    let device = TestRuntime::start(&server).await;
    let core = &device.runtime;
    let grant = core
        .approve_browser(&[account()], PersonProof::MasterPassword(PASSWORD.into()))
        .await
        .unwrap();
    let token = core.connect_browser(grant).await.unwrap();
    let access = core.browser_access(&token).await.unwrap();
    let page = BrowserPage {
        origin: "https://www.shop.example".into(),
        tab_id: 7,
        frame_id: 0,
        document_id: "shown".into(),
    };
    let action = BrowserAction::Browse {
        query: Some(String::new()),
        vault_id: Some("work".into()),
        include: None,
        category: None,
    };
    let BrowserAnswer::Rows {
        hits,
        logins,
        rows,
        vaults,
    } = core
        .browser_action(
            &access,
            account(),
            page,
            action,
            None,
            RequestCancellation::new(),
        )
        .await
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(hits, ["other"]);
    assert!(rows.len() < 17);
    let vault = vaults.iter().find(|it| it.vault_id == "private").unwrap();
    assert_eq!(vault.item_count, 16);
    assert_eq!(logins.logins.len(), 1);
    assert_eq!(logins.logins[0].item_id, "shop");
}

fn shop_page() -> BrowserPage {
    BrowserPage {
        origin: "https://shop.example".into(),
        tab_id: 7,
        frame_id: 0,
        document_id: "shop-document".into(),
    }
}

async fn approve(core: &Runtime, accounts: &[AccountId]) -> BrowserAccess {
    let grant = core
        .approve_browser(accounts, PersonProof::MasterPassword(PASSWORD.into()))
        .await
        .unwrap();
    let token = core.connect_browser(grant).await.unwrap();
    core.browser_access(&token).await.unwrap()
}

fn shopper(password: &str) -> crate::ItemDraft {
    let mut shop = login("Shop");
    if let crate::ItemDraft::Login(data) = &mut shop {
        data.url = Some(shop_page().origin);
        data.password = Some(password.into());
    }
    shop
}

#[tokio::test]
async fn each_continuation_uses_only_the_chosen_account_in_the_tab() {
    let first = TestServer::new();
    let second = TestServer::new();
    for (server, name) in [(&first, "first"), (&second, "second")] {
        server.add_vault(name, Holds::AsOwner);
        server.add_item(name, name, &shopper(name));
    }
    let device = TestRuntime::start_with_two_accounts(&first, &second).await;
    let core = &device.runtime;
    let access = approve(core, &[account(), other_account()]).await;
    let act = |id, action| {
        core.browser_action(
            &access,
            id,
            shop_page(),
            action,
            None,
            RequestCancellation::new(),
        )
    };
    let mut choices = Vec::new();
    for (id, name) in [(account(), "first"), (other_account(), "second")] {
        let BrowserAnswer::Rows { rows, .. } = act(
            id.clone(),
            BrowserAction::Browse {
                query: None,
                vault_id: None,
                include: None,
                category: None,
            },
        )
        .await
        .unwrap() else {
            panic!()
        };
        let guard = rows[0].guard.clone();
        let reply = act(
            id.clone(),
            BrowserAction::FillFields {
                guard: guard.clone(),
                shown_origin: shop_page().origin,
                confirmed_for: None,
                place: Some("7".into()),
                wanted: vec![PageValue::UserName],
            },
        )
        .await
        .unwrap();
        assert!(matches!(
            reply,
            BrowserAnswer::FilledIn { has_more: true, .. }
        ));
        choices.push((id, name, guard));
    }
    for (id, name, guard) in choices.into_iter().rev() {
        let BrowserAnswer::FilledIn { values, .. } = act(
            id,
            BrowserAction::ContinueFill {
                guard,
                place: "7".into(),
                wanted: vec![PageValue::Password],
                user_name: None,
            },
        )
        .await
        .unwrap() else {
            panic!()
        };
        assert_eq!(values[0].text, name);
    }
}

#[tokio::test]
async fn a_new_revision_wins_while_a_browser_mutation_waits_for_the_item() {
    let server = TestServer::new();
    server.add_vault("private", Holds::AsOwner);
    server.add_vault("work", Holds::AsOwner);
    server.add_item("private", "shop", &shopper("original"));
    let device = TestRuntime::start(&server).await;
    let core = &device.runtime;
    let access = approve(core, &[account()]).await;
    let act = |action| {
        core.browser_action(
            &access,
            account(),
            shop_page(),
            action,
            None,
            RequestCancellation::new(),
        )
    };
    let BrowserAnswer::Rows { rows, .. } = act(BrowserAction::Browse {
        query: None,
        vault_id: None,
        category: None,
        include: None,
    })
    .await
    .unwrap() else {
        panic!()
    };
    let guard = rows[0].guard.clone();
    let turn = core
        .item_turn(&account(), "shop", &RequestCancellation::new())
        .await
        .unwrap();
    let mut waiting = Vec::new();
    for action in [
        BrowserAction::SetLoginAddress {
            guard: guard.clone(),
            address: shop_page().origin,
            belongs: true,
        },
        BrowserAction::SetLoginCode {
            guard: guard.clone(),
            link: "otpauth://totp/Shop?secret=GEZDGNBVGY3TQOJQ".into(),
        },
        BrowserAction::MoveItem {
            guard: guard.clone(),
            target_vault_id: "work".into(),
        },
        BrowserAction::TrashItem { guard },
    ] {
        let mut future = Box::pin(act(action));
        tokio::select! { biased; _=&mut future=>panic!("a mutation skipped the Item writer"), ()=tokio::task::yield_now()=>{} }
        waiting.push(future);
    }
    server.edit_item("shop", &shopper("updated"));
    device.deliver().await;
    drop(turn);
    for pending in waiting {
        assert!(
            pending.await.is_err(),
            "a choice wrote to a different revision"
        );
    }
    assert!(!device.has_pending_work());
}

#[tokio::test]
async fn an_exact_match_takes_precedence_only_if_its_account_is_approved() {
    let first = TestServer::new();
    let second = TestServer::new();
    first.add_vault("private", Holds::AsOwner);
    second.add_vault("work", Holds::AsOwner);
    let mut other = shopper("sibling");
    if let crate::ItemDraft::Login(login) = &mut other {
        login.url = Some("https://accounts.shop.example".into());
    }
    first.add_item("private", "alternate", &other);
    second.add_item("work", "exact", &shopper("exact"));
    let device = TestRuntime::start_with_two_accounts(&first, &second).await;
    let core = &device.runtime;
    for ids in [vec![account()], vec![account(), other_account()]] {
        let access = approve(core, &ids).await;
        for id in &ids {
            let BrowserAnswer::Rows { logins, .. } = core
                .browser_action(
                    &access,
                    id.clone(),
                    shop_page(),
                    BrowserAction::Browse {
                        query: None,
                        vault_id: None,
                        category: None,
                        include: None,
                    },
                    None,
                    RequestCancellation::new(),
                )
                .await
                .unwrap()
            else {
                panic!()
            };
            assert_eq!(
                logins.logins.len(),
                usize::from(ids.len() == 1 || *id == other_account())
            );
        }
    }
}

#[tokio::test]
async fn a_passkey_assertion_is_bound_to_the_login_until_the_final_release() {
    let device = passkeys_tests::device().await;
    let passkey = passkeys_tests::wanted(passkeys_tests::at_the_shop());
    let created = passkeys_tests::create_passkey(&device, passkey.clone()).await;
    let core = &device.runtime;
    let access = approve(core, &[account()]).await;
    let page = BrowserPage {
        origin: passkey.origin,
        ..shop_page()
    };
    let act = |action| {
        core.browser_action(
            &access,
            account(),
            page.clone(),
            action,
            None,
            RequestCancellation::new(),
        )
    };
    let question = crate::BrowserPasskey::Use {
        challenge: passkey.challenge,
        rp_id: passkey.rp_id,
        must_verify: false,
        allowed: vec![created.credential_id],
    };
    let BrowserAnswer::Choices { mut choices } = act(BrowserAction::Passkeys {
        question: question.clone(),
    })
    .await
    .unwrap() else {
        panic!()
    };
    let action = BrowserAction::ChoosePasskey {
        question,
        choice: Box::new(choices.remove(0)),
    };
    let answer = act(action.clone()).await.unwrap();
    assert!(matches!(answer, BrowserAnswer::Used { .. }));
    device
        .accept(RuntimeRequest::TrashItem {
            account_id: account(),
            item_id: "shop".into(),
        })
        .await;
    device.settle().await;
    assert!(
        !core.release_browser_answer(&access, &account(), action.selected_item(), |valid| valid)
    );
}

#[tokio::test]
async fn only_the_master_password_proves_to_a_website_who_somebody_is() {
    let device = passkeys_tests::device().await;
    let passkey = passkeys_tests::wanted(passkeys_tests::at_the_shop());
    let created = passkeys_tests::create_passkey(&device, passkey.clone()).await;
    let core = &device.runtime;
    let access = approve(core, &[account()]).await;
    let page = BrowserPage {
        origin: passkey.origin,
        ..shop_page()
    };
    let act = |action, proof| {
        let cancellation = RequestCancellation::new();
        core.browser_action(
            &access,
            account(),
            page.clone(),
            action,
            proof,
            cancellation,
        )
    };
    let question = crate::BrowserPasskey::Use {
        challenge: passkey.challenge,
        rp_id: passkey.rp_id,
        must_verify: true,
        allowed: vec![created.credential_id],
    };
    let choices = BrowserAction::Passkeys {
        question: question.clone(),
    };
    let BrowserAnswer::Choices { mut choices } = act(choices, None).await.unwrap() else {
        panic!()
    };
    let choose = BrowserAction::ChoosePasskey {
        question,
        choice: Box::new(choices.remove(0)),
    };
    let refused = act(choose.clone(), None).await;
    assert_eq!(refused.err().unwrap().code, RuntimeErrorCode::AccessDenied);
    let wrong = PersonProof::MasterPassword("wrong".into());
    let wrong = core.approve_browser(&[account()], wrong).await;
    assert_eq!(
        wrong.err().unwrap().code,
        RuntimeErrorCode::CredentialsRejected
    );

    // It is checked here, so it works without a connection.
    device.server.state().offline = true;
    let right = PersonProof::MasterPassword(PASSWORD.into());
    let proof = core.approve_browser(&[account()], right).await.unwrap();
    let BrowserAnswer::Used { assertion } = act(choose, Some(proof)).await.unwrap() else {
        panic!()
    };
    let flags = passkeys_tests::bytes(&assertion.authenticator_data)[32];
    assert_eq!(flags & 0x04, 0x04);
}

#[tokio::test]
async fn saving_without_a_prompt_requires_a_personal_vault_at_acceptance() {
    let server = TestServer::new();
    server.add_vault("private", Holds::AsOwner);
    server.add_vault("converted", Holds::AsOwner);
    let device = TestRuntime::start(&server).await;
    let core = &device.runtime;
    let access = approve(core, &[account()]).await;
    let act = |action| {
        core.browser_action(
            &access,
            account(),
            shop_page(),
            action,
            None,
            RequestCancellation::new(),
        )
    };
    let generated = "only here";
    act(BrowserAction::NoteMadePassword {
        password: generated.into(),
        address: Some(shop_page().origin),
        waits_for: None,
    })
    .await
    .unwrap();
    let BrowserAnswer::Places { places, .. } = act(BrowserAction::SavePlaces {
        submitted_origin: shop_page().origin,
        user_name: "mira".into(),
        password: generated.into(),
    })
    .await
    .unwrap() else {
        panic!()
    };
    assert!(places.iter().all(|p| !p.shared));
    server.change(|state| {
        state.vault_mut("converted").shared = true;
        state.event("vault_updated", "vault", "converted", Some("converted"));
    });
    device.deliver().await;
    let save = |vault: &str, password: &str, automatic| BrowserAction::CreateLogin {
        automatic,
        vault_id: vault.into(),
        data: Box::new(crate::protocol::EditableLoginItemData::from(
            &crate::LoginItemData {
                title: "Shop".into(),
                username: Some("mira".into()),
                password: Some(password.into()),
                url: Some(shop_page().origin),
                ..Default::default()
            },
        )),
    };
    assert!(act(save("converted", generated, true)).await.is_err());
    assert!(act(save("private", "typed", true)).await.is_err());
    assert!(matches!(
        act(save("private", generated, true)).await.unwrap(),
        BrowserAnswer::Accepted { .. }
    ));
    assert!(matches!(
        act(save("converted", "selected", false)).await.unwrap(),
        BrowserAnswer::Accepted { .. }
    ));
}

#[tokio::test]
async fn saving_matches_filling_and_suggests_the_neighbour_named_or_last_vault() {
    let server = TestServer::new();
    for (id, name) in [("a", "Private"), ("b", "Office"), ("c", "Books")] {
        server.add_vault(id, Holds::AsOwner);
        server.state().rename_vault(id, name);
    }
    server.add_item("c", "shop", &shopper("saved"));
    let device = TestRuntime::start(&server).await;
    device
        .request(RuntimeRequest::NoteVaultOpened {
            account_id: account(),
            vault_id: "b".into(),
        })
        .await
        .unwrap();
    device.settle().await;
    let core = &device.runtime;
    let access = approve(core, &[account()]).await;
    let act = |origin: &str, action| {
        core.browser_action(
            &access,
            account(),
            BrowserPage {
                origin: origin.into(),
                ..shop_page()
            },
            action,
            None,
            RequestCancellation::new(),
        )
    };
    let offer = |origin: &str, name: &str, password: &str| {
        act(
            origin,
            BrowserAction::SavePlaces {
                submitted_origin: origin.into(),
                user_name: name.into(),
                password: password.into(),
            },
        )
    };
    let redirect = || BrowserAction::SavePlaces {
        submitted_origin: shop_page().origin,
        user_name: "user".into(),
        password: "saved".into(),
    };
    assert!(matches!(
        act("https://other.example", redirect()).await.unwrap(),
        BrowserAnswer::Elsewhere
    ));
    assert!(matches!(
        act("https://accounts.shop.example", redirect())
            .await
            .unwrap(),
        BrowserAnswer::Places { known: true, .. }
    ));
    for origin in ["https://www.shop.example", "https://accounts.shop.example"] {
        assert!(matches!(
            offer(origin, "USER ", "saved").await.unwrap(),
            BrowserAnswer::Places { known: true, .. }
        ));
        let BrowserAnswer::Places { places, .. } = offer(origin, "user", "changed").await.unwrap()
        else {
            panic!()
        };
        assert_eq!(places[0].guard.as_ref().unwrap().item_id, "shop");
    }
    for (origin, vault) in [
        ("https://www.shop.example", "c"),
        ("https://books.example", "c"),
        ("https://unrelated.example", "b"),
    ] {
        let BrowserAnswer::Places { places, .. } = offer(origin, "new", "typed").await.unwrap()
        else {
            panic!()
        };
        assert_eq!(places[0].vault_id, vault);
    }
    let origin = "https://www.shop.example";
    let BrowserAnswer::Places { places, .. } = offer(origin, "user", "changed").await.unwrap()
    else {
        panic!()
    };
    let change = BrowserAction::ChangePassword {
        guard: places[0].guard.clone().unwrap(),
        password: "changed".into(),
    };
    assert!(act("https://unrelated.example", change.clone())
        .await
        .is_err());
    assert!(matches!(
        act(origin, change).await.unwrap(),
        BrowserAnswer::Accepted { .. }
    ));
}

#[tokio::test]
async fn outside_links_cannot_be_published_by_an_unlocked_remote_account() {
    let server = TestServer::new();
    let device = TestRuntime::start(&server).await;
    assert!(device
        .runtime
        .publish_outside_links(&account(), PASSWORD.into(), async {
            panic!("a remote Account cannot publish links");
        })
        .await
        .is_err());
}
