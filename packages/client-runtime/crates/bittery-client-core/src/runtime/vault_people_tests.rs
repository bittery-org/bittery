//! Who is in a Vault, and who changed an Item last.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::ItemAuthor;

const TEAM: &str = "vault-team";
const HOME: &str = "vault-home";

fn server() -> Arc<TestServer> {
    let server = TestServer::new();
    server.add_vault(TEAM, Holds::AsMember);
    server.add_vault(HOME, Holds::AsOwner);
    server.add_item(TEAM, "wiki", &login("Wiki"));
    server.add_member(TEAM, "jonas", "Jonas");
    server
}

fn member(name: &str) -> ItemAuthor {
    ItemAuthor::Member { name: name.into() }
}

#[tokio::test]
async fn the_names_in_a_vault_follow_who_comes_and_goes() {
    let server = server();
    let device = TestRuntime::start(&server).await;
    assert_eq!(device.members(TEAM), ["User One", "Vera", "Jonas"]);
    assert_eq!(device.members(HOME), ["User One"]);
    let vault = device.vaults().into_iter().find(|it| it.vault_id == TEAM);
    let you: Vec<_> = vault.unwrap().members.iter().map(|it| it.is_you).collect();
    assert_eq!(you, [true, false, false]);

    server.add_member(TEAM, "karla", "Karla");
    device.settle().await;
    assert_eq!(device.members(TEAM), ["User One", "Vera", "Jonas", "Karla"]);

    server.add_member(TEAM, "karla", "Karla Nord");
    server.remove_member(TEAM, "jonas");
    device.settle().await;
    assert_eq!(device.members(TEAM), ["User One", "Vera", "Karla Nord"]);
}

#[tokio::test]
async fn a_device_without_a_connection_still_knows_who_is_in_a_vault() {
    let server = server();
    let device = TestRuntime::start(&server).await;
    server.state().offline = true;
    let device = device.crash_and_restart().await;
    device.unlock().await;
    assert_eq!(device.members(TEAM), ["User One", "Vera", "Jonas"]);
}

#[tokio::test]
async fn an_item_says_who_changed_it_last() {
    let server = server();
    let device = TestRuntime::start(&server).await;
    let author = || device.item("wiki").unwrap().changed_by;
    assert_eq!(author(), ItemAuthor::You);

    server.edit_item_as("jonas", "wiki", &login("Wiki of Jonas"));
    device.settle().await;
    assert_eq!(author(), member("Jonas"));

    server.add_member(TEAM, "jonas", "Jonas Nord");
    device.settle().await;
    assert_eq!(author(), member("Jonas Nord"));

    server.remove_member(TEAM, "jonas");
    device.settle().await;
    assert_eq!(author(), ItemAuthor::FormerMember);

    server.state().offline = true;
    device.accept(device.edit("wiki", "Mine")).await;
    device.settle().await;
    assert_eq!(author(), ItemAuthor::You);
}

#[tokio::test]
async fn the_names_go_with_the_vault_and_with_a_lock() {
    let server = server();
    let device = TestRuntime::start(&server).await;
    assert!(device.everything_stored().await.contains("Jonas"));

    device.lock().await;
    assert!(device.vaults().is_empty());
    device.unlock().await;
    assert_eq!(device.members(TEAM), ["User One", "Vera", "Jonas"]);

    server.hide_vaults(&[TEAM]);
    device.settle().await;
    assert_eq!(device.vault_ids(), [HOME]);
    assert!(!device.everything_stored().await.contains("Jonas"));
}

/// Counts what a host would get.
#[derive(Default)]
struct Frames(AtomicU64);

impl ObservationSink for Frames {
    fn publish(&self, _: RuntimeProjection) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }

    fn retract(&self) {}
}

#[tokio::test]
async fn a_changed_item_does_not_send_sixty_vaults_with_twenty_people_again() {
    let server = TestServer::new();
    for number in 0..60 {
        let vault_id = format!("vault-{number}");
        server.add_vault(&vault_id, Holds::AsOwner);
        for person in 0..19 {
            server.add_member(&vault_id, &format!("person-{person}"), "Somebody");
        }
    }
    server.add_item("vault-7", "wiki", &login("Wiki"));
    let device = TestRuntime::start(&server).await;
    let catalog = Arc::new(Frames::default());
    let request = ObservationRequest::WritableVaultCatalog;
    let _observation = device.runtime.observe(request, catalog.clone()).unwrap();
    let sent = (device.vault_frames(), catalog.0.load(Ordering::SeqCst));

    device.accept(device.edit("wiki", "Wiki 2")).await;
    device.accept(create("vault-8", "Router")).await;
    device.deliver().await;
    assert_eq!(server.contents().len(), 2);
    let now = || (device.vault_frames(), catalog.0.load(Ordering::SeqCst));
    assert_eq!(now(), sent);
    assert_eq!(device.members("vault-7").len(), 20);

    server.change(|state| state.rename_vault("vault-7", "Customers"));
    device.settle().await;
    assert_eq!(now(), (sent.0 + 1, sent.1 + 1));
}
