//! How much goes with a Vault.
use super::test_runtime::*;
use super::test_server::*;
use super::*;

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";

async fn count(device: &TestRuntime, vault_id: &str) -> (u32, u32) {
    let request = RuntimeRequest::CountVaultItems {
        account_id: account(),
        vault_id: vault_id.into(),
    };
    match device.request(request).await.unwrap() {
        RuntimeResponse::VaultItemsCounted { items, trashed } => (items, trashed),
        other => panic!("expected two numbers, got {other:?}"),
    }
}

#[tokio::test]
async fn everything_that_goes_with_a_vault_is_counted() {
    let server = TestServer::new();
    for vault_id in [HOME, WORK] {
        server.add_vault(vault_id, Holds::AsOwner);
    }
    for item_id in ["bank", "mail", "wiki"] {
        server.add_item(HOME, item_id, &login(item_id));
    }
    let device = TestRuntime::start(&server).await;
    assert_eq!(count(&device, HOME).await, (3, 0));
    assert_eq!(count(&device, WORK).await, (0, 0));

    // What waits to be sent counts at once, and once it is there it counts the same.
    device.server.state().offline = true;
    device.accept(trash("bank")).await;
    device.accept(move_item("mail", WORK)).await;
    device.accept(create(HOME, "New")).await;
    device.accept(import(HOME, &["One", "Two"])).await;
    assert_eq!(count(&device, HOME).await, (4, 1));
    assert_eq!(count(&device, WORK).await, (1, 0));
    device.server.state().offline = false;
    device.deliver().await;
    device.wait_a_while().await;
    assert_eq!(count(&device, HOME).await, (4, 1));

    // One that nobody can read here goes as well.
    device.server.change(|state| state.spoil_item("wiki"));
    device.wait_a_while().await;
    assert_eq!(device.unreadable(), ["wiki"]);
    assert_eq!(count(&device, HOME).await, (4, 1));

    device.lock().await;
    let request = RuntimeRequest::CountVaultItems {
        account_id: account(),
        vault_id: HOME.into(),
    };
    assert!(device.request(request).await.is_err());
}

/// The Server has the Import, and only the answer is lost. Whoever confirms a number that is too large deletes what
/// others put into the Vault meanwhile.
#[tokio::test]
async fn an_import_that_has_arrived_is_not_counted_twice() {
    let server = TestServer::new();
    for vault_id in [HOME, WORK] {
        server.add_vault(vault_id, Holds::AsOwner);
    }
    let device = TestRuntime::start(&server).await;
    server.state().lose_replies = 1;
    let work = device.accept(import(HOME, &["One", "Two"])).await;
    device.settle().await;
    server.state().writes_fail = true;
    server.hint();
    device.wait_a_while().await;
    assert_eq!(device.items().len(), 2);
    assert_eq!(count(&device, HOME).await, (2, 0));

    let [one, two] = &work.item_ids[..] else {
        panic!("two Items were imported")
    };
    device.accept(move_item(one, WORK)).await;
    assert_eq!(count(&device, HOME).await, (1, 0));
    assert_eq!(count(&device, WORK).await, (1, 0));

    // Somebody else erases the other one.
    server.change(|state| {
        state.items.retain(|item| item.id != *two);
        state.event("item_permanently_deleted", "item", two, Some(HOME));
    });
    device.wait_a_while().await;
    assert_eq!(count(&device, HOME).await, (0, 0));
    // Once the answers arrive, nothing changes any more.
    server.state().writes_fail = false;
    device.deliver().await;
    device.wait_a_while().await;
    assert_eq!(count(&device, HOME).await, (0, 0));
    assert_eq!(count(&device, WORK).await, (1, 0));
}

fn delete(vault_id: &str, (items, trashed): (u32, u32)) -> RuntimeRequest {
    RuntimeRequest::DeleteVault {
        account_id: account(),
        vault_id: vault_id.into(),
        items,
        trashed,
    }
}

/// Something came in while the person read the question, and this Device already knows of it.
#[tokio::test]
async fn a_vault_with_more_in_it_than_confirmed_is_not_deleted() {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_item(HOME, "bank", &login("Bank"));
    let device = TestRuntime::start(&server).await;
    let confirmed = count(&device, HOME).await;
    device.accept(create(HOME, "New")).await;

    let refused = device.request(delete(HOME, confirmed)).await.unwrap_err();
    assert_eq!(refused.code, RuntimeErrorCode::VaultHasChanged);

    let confirmed = count(&device, HOME).await;
    device.request(delete(HOME, confirmed)).await.unwrap();
    device.deliver().await;
    assert!(device.server.state().vaults.is_empty());
}

/// The person confirmed without a connection, and a colleague has saved something there meanwhile.
#[tokio::test]
async fn a_vault_that_got_more_at_the_server_stays_until_the_person_confirms_again() {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_item(HOME, "bank", &login("Bank"));
    let device = TestRuntime::start(&server).await;
    device.server.state().offline = true;
    let confirmed = count(&device, HOME).await;
    device.request(delete(HOME, confirmed)).await.unwrap();
    device.server.add_item(HOME, "mail", &login("Mail"));
    device.server.state().offline = false;
    device.deliver().await;
    device.wait_a_while().await;

    assert_eq!(device.server.state().vaults.len(), 1);
    let unsaved = device.unsaved();
    assert_eq!(unsaved.len(), 1);
    assert_eq!(unsaved[0].rejection_code, "vault_has_changed");
    assert_eq!(count(&device, HOME).await, (2, 0));

    let confirmed = count(&device, HOME).await;
    device.request(delete(HOME, confirmed)).await.unwrap();
    device.deliver().await;
    assert!(device.server.state().vaults.is_empty());
}
