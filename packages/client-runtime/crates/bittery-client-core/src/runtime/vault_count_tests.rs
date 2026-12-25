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
