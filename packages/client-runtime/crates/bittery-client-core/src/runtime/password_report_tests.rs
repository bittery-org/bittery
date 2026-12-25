//! Which passwords the report names, and which Items it leaves out.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::protocol::{PasswordProblem, PasswordReportProjection, Protects};
use crate::ItemDraft;

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";
const GOOD: &str = "vK4#pLq9!zRt7wXn";
const ALSO_GOOD: &str = "Gd8$mWc2?hTy5bQs";

#[derive(Default)]
struct Reports(Mutex<Vec<PasswordReportProjection>>);

impl ObservationSink for Reports {
    fn publish(&self, projection: RuntimeProjection) {
        if let RuntimeProjection::PasswordReport(report) = projection {
            self.0.lock().unwrap().push(report);
        }
    }
    fn retract(&self) {
        self.0.lock().unwrap().clear();
    }
}

impl Reports {
    fn last(&self) -> PasswordReportProjection {
        self.0.lock().unwrap().last().expect("a report").clone()
    }
    fn count(&self) -> usize {
        self.0.lock().unwrap().len()
    }
    fn groups(&self) -> Vec<(PasswordProblem, Vec<String>)> {
        let name = |group: &crate::protocol::PasswordGroup| {
            let names = group.passwords.iter().map(|it| it.item.title.clone());
            (group.problem, names.collect())
        };
        self.last().groups.iter().map(name).collect()
    }
}

fn with_password(title: &str, password: &str) -> ItemDraft {
    let ItemDraft::Login(mut data) = login(title) else {
        unreachable!("a Login")
    };
    data.password = Some(password.into());
    ItemDraft::Login(data)
}

async fn device(items: &[(&str, &str, &str)]) -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_vault(WORK, Holds::AsMember);
    server.state().vault_mut(WORK).role = "read-only";
    for (vault_id, title, password) in items {
        server.add_item(vault_id, title, &with_password(title, password));
    }
    TestRuntime::start(&server).await
}

fn open(device: &TestRuntime) -> (Arc<Reports>, Arc<ObservationHandle>) {
    let reports = Arc::new(Reports::default());
    let request = ObservationRequest::PasswordReport {
        account_id: account(),
    };
    let handle = device.runtime.observe(request, reports.clone()).unwrap();
    (reports, handle)
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[tokio::test]
async fn what_opens_more_than_itself_comes_first() {
    let device = device(&[
        (HOME, "Forum", GOOD),
        (HOME, "Blog", GOOD),
        (HOME, "GitHub", ALSO_GOOD),
        (HOME, "Notes", ALSO_GOOD),
        (HOME, "Zalando", "sommer"),
        (HOME, "PayPal", "sommer1"),
    ])
    .await;
    let (reports, _open) = open(&device);
    device.settle().await;
    let report = reports.last();
    assert!(report.is_rated);
    assert_eq!((report.total, report.to_change), (6, 4));
    assert_eq!(
        reports.groups(),
        [
            (PasswordProblem::Reused, names(&["GitHub", "Notes"])),
            (PasswordProblem::Reused, names(&["Blog", "Forum"])),
            (PasswordProblem::Weak, names(&["PayPal", "Zalando"])),
        ]
    );
    let [github, notes] = &report.groups[0].passwords[..] else {
        panic!("two Items")
    };
    assert_eq!(github.protects, Some(Protects::Code));
    // They belong together by their Items.
    assert_eq!(github.same_as.as_deref(), Some("GitHub"));
    assert_eq!(notes.same_as, github.same_as);
    assert_eq!(report.groups[2].passwords[0].same_as, None);
}

#[tokio::test]
async fn whoever_shares_a_password_that_is_easy_to_guess_changes_all_of_them() {
    let device = device(&[(HOME, "One", "sommer"), (HOME, "Two", "sommer")]).await;
    let (reports, _open) = open(&device);
    device.settle().await;
    let report = reports.last();
    assert_eq!(report.to_change, 2);
    assert!(report.groups[0].is_also_weak);
    assert_eq!(report.groups.len(), 1);
}

#[tokio::test]
async fn trash_and_items_without_a_password_do_not_count_but_a_vault_to_read_does() {
    let device = device(&[
        (HOME, "One", GOOD),
        (HOME, "Two", GOOD),
        (HOME, "Empty", ""),
        (WORK, "Wiki", "sommer"),
    ])
    .await;
    let (reports, _open) = open(&device);
    device.settle().await;
    assert_eq!(reports.last().total, 3);
    assert_eq!(
        reports.groups(),
        [
            (PasswordProblem::Reused, names(&["One", "Two"])),
            (PasswordProblem::Weak, names(&["Wiki"])),
        ]
    );
    device.accept(trash("Two")).await;
    device.settle().await;
    assert_eq!(reports.last().total, 2);
    assert_eq!(
        reports.groups(),
        [(PasswordProblem::Weak, names(&["Wiki"]))]
    );
}

#[tokio::test]
async fn nothing_says_that_a_vault_is_hidden_while_travelling() {
    let device = device(&[(HOME, "One", GOOD), (WORK, "Two", GOOD)]).await;
    let (reports, _open) = open(&device);
    device.settle().await;
    assert_eq!(reports.last().to_change, 1);
    device.server.hide_vaults(&[WORK]);
    device.settle().await;
    let report = reports.last();
    assert_eq!((report.total, report.to_change), (1, 0));
    assert!(report.groups.is_empty());
}

#[tokio::test]
async fn a_new_password_is_looked_at_and_a_new_name_is_not_sent_twice() {
    let device = device(&[(HOME, "One", "sommer")]).await;
    let (reports, _open) = open(&device);
    device.settle().await;
    assert_eq!(reports.last().to_change, 1);
    device
        .accept(device.edit_to("One", with_password("One", GOOD)))
        .await;
    device.settle().await;
    let report = reports.last();
    assert!(report.is_rated);
    assert_eq!(report.to_change, 0);
    // Something else of the Account changes.
    let before = reports.count();
    device
        .request(RuntimeRequest::NoteItemUsed {
            account_id: account(),
            item_id: "One".into(),
        })
        .await
        .unwrap();
    device.settle().await;
    assert_eq!(reports.count(), before);
}

#[tokio::test]
async fn a_lock_takes_the_report_away_and_an_unlock_brings_it_back() {
    let device = device(&[(HOME, "One", "sommer")]).await;
    let (reports, _open) = open(&device);
    device.settle().await;
    device.lock().await;
    assert_eq!(reports.count(), 0);
    let stored = device.disk.stored().await;
    assert!(!stored.contains("isAlsoWeak") && !stored.contains("sommer"));
    device.unlock().await;
    device.settle().await;
    assert_eq!(reports.last().to_change, 1);
}

#[tokio::test]
async fn a_leaked_password_comes_before_everything_else_and_only_there() {
    use sha1::{Digest, Sha1};
    let device = device(&[
        (HOME, "NAS", GOOD),
        (HOME, "OTTO", GOOD),
        (HOME, "Forum", "sommer"),
        (HOME, "PayPal", "sommer"),
    ])
    .await;
    let leaked = hex::encode_upper(Sha1::digest(b"sommer"));
    device.server.state().leaks = vec![(leaked, 9)];
    let (reports, _open) = open(&device);
    let is_on = true;
    device
        .request(RuntimeRequest::SetLeakCheck {
            account_id: account(),
            is_on,
        })
        .await
        .unwrap();
    assert_eq!(reports.last().leaks.unchecked, 4);
    device.use_the_page().await;
    for _ in 0..20 {
        device.advance(5_000).await;
    }
    let report = reports.last();
    assert_eq!((report.total, report.to_change), (4, 3));
    assert_eq!((report.leaks.is_on, report.leaks.unchecked), (true, 0));
    assert_eq!(
        reports.groups(),
        [
            (PasswordProblem::Leaked, names(&["PayPal", "Forum"])),
            (PasswordProblem::Reused, names(&["NAS", "OTTO"])),
        ]
    );
}

#[tokio::test]
async fn no_name_and_no_password_is_in_what_is_printed() {
    let device = device(&[(HOME, "One", "sommer")]).await;
    let (reports, _open) = open(&device);
    device.settle().await;
    let report = reports.last();
    let sent = serde_json::to_string(&report).unwrap();
    assert!(sent.contains("One") && !sent.contains("sommer"));
    let printed = format!("{:?}", RuntimeProjection::PasswordReport(report));
    assert!(!printed.contains("One"));
}

#[tokio::test]
async fn who_left_stands_beside_the_groups_and_what_matters_most_comes_first() {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_vault(WORK, Holds::AsOwner);
    server.slip_in(WORK, "paula");
    for (vault_id, title, password) in [
        (WORK, "Forum", GOOD),
        (WORK, "Zeitung", "sommer"),
        (WORK, "PayPal", ALSO_GOOD),
        (HOME, "Router", "Never seen 4711 by anybody"),
    ] {
        server.add_item(vault_id, title, &with_password(title, password));
    }
    let device = TestRuntime::start(&server).await;
    let (reports, _open) = open(&device);
    device.sleep(60_000);
    server.remove_member(WORK, "paula");
    device.settle().await;
    let report = reports.last();
    assert_eq!(report.former_members.len(), 1);
    let seen: Vec<_> = report.seen.iter().map(|it| &it.item.title).collect();
    assert_eq!(seen, ["PayPal", "Zeitung", "Forum"]);
    // That alone is no reason to change a password.
    assert_eq!(report.to_change, 1);
}
