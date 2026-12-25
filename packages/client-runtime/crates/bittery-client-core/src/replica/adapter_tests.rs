//! The same cases for every place that can hold the store. IndexedDB runs them in TypeScript.
use super::{
    InMemoryReplica, ReplicaPersistence, ReplicaPersistenceRequest, ReplicaPersistenceResponse,
    SqliteReplica,
};
use crate::test_fixtures::now;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize)]
struct Cases {
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    steps: Vec<Step>,
}

#[derive(Deserialize)]
struct Step {
    request: ReplicaPersistenceRequest,
    response: ReplicaPersistenceResponse,
}

fn run_every_case(start: impl Fn() -> Box<dyn ReplicaPersistence>) {
    let cases: Cases =
        serde_json::from_str(include_str!("../../../../replica-adapter-cases.json")).unwrap();
    for case in cases.cases {
        let adapter = start();
        for (index, step) in case.steps.into_iter().enumerate() {
            let response = now(adapter.invoke(step.request)).unwrap();
            assert_eq!(
                sorted(response),
                sorted(step.response),
                "{}: step {index}",
                case.name
            );
        }
    }
}

fn sorted(response: ReplicaPersistenceResponse) -> serde_json::Value {
    let mut response = serde_json::to_value(response).unwrap();
    if let Some(rows) = response["rows"].as_array_mut() {
        rows.sort_by_key(ToString::to_string);
    }
    response
}

/// A path for one test. Its file goes away with it.
struct TemporaryFile(PathBuf);

impl TemporaryFile {
    fn new() -> Self {
        let name = format!(
            "bittery-replica-{}.sqlite",
            bittery_crypto_core::generate_uuid()
        );
        Self(std::env::temp_dir().join(name))
    }
}

impl Drop for TemporaryFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[test]
fn memory_keeps_the_contract() {
    run_every_case(|| Box::new(InMemoryReplica::default()));
}

#[test]
fn sqlite_keeps_the_contract() {
    run_every_case(|| Box::new(SqliteReplica::open(":memory:").unwrap()));
}

/// The person resets their local data then. Nothing is changed before.
#[test]
fn a_database_of_another_version_or_program_is_refused_until_it_is_replaced() {
    let of_another_version = "PRAGMA application_id = 1112822361; PRAGMA user_version = 2;";
    let of_another_program = "CREATE TABLE notes (text TEXT);";
    for foreign in [of_another_version, of_another_program] {
        let file = TemporaryFile::new();
        let connection = rusqlite::Connection::open(&file.0).unwrap();
        connection.execute_batch(foreign).unwrap();
        drop(connection);
        let before = std::fs::read(&file.0).unwrap();

        assert!(SqliteReplica::open(&file.0).is_err());
        assert_eq!(std::fs::read(&file.0).unwrap(), before);

        let store = SqliteReplica::closed(&file.0);
        store.recreate().unwrap();
        drop(store);
        assert!(SqliteReplica::open(&file.0).is_ok());
    }
}

/// The app and its extension for AutoFill are two processes with one file.
#[test]
fn whoever_writes_waits_for_another_process_that_writes() {
    let account = "a";
    let writes = [
        serde_json::json!({ "type": "commit", "commit": {
            "accountId": account, "expectedMark": "1",
            "head": { "mark": "2", "payload": "head" }, "put": [], "delete": []
        } }),
        serde_json::json!({ "type": "deleteAccount", "accountId": account }),
        serde_json::json!({ "type": "wipeDevice" }),
    ];
    let while_another_writes = |file: &TemporaryFile, act: &(dyn Fn() + Sync)| {
        let other = rusqlite::Connection::open(&file.0).unwrap();
        other.execute_batch("BEGIN IMMEDIATE;").unwrap();
        std::thread::scope(|scope| {
            let acting = scope.spawn(act);
            std::thread::sleep(std::time::Duration::from_millis(200));
            assert!(!acting.is_finished());
            other.execute_batch("COMMIT;").unwrap();
            acting.join().unwrap();
        });
    };
    for write in writes {
        let file = TemporaryFile::new();
        let store = SqliteReplica::open(&file.0).unwrap();
        let first = rusqlite::Connection::open(&file.0).unwrap();
        let head = "INSERT INTO heads VALUES ('a', '1', 'head');";
        first.execute_batch(head).unwrap();
        while_another_writes(&file, &|| {
            let request = serde_json::from_value(write.clone()).unwrap();
            let answer = now(store.invoke(request)).unwrap();
            assert_ne!(
                answer,
                ReplicaPersistenceResponse::Committed { applied: false }
            );
        });
    }
    // Both start for the first time.
    let file = TemporaryFile::new();
    while_another_writes(&file, &|| {
        SqliteReplica::open(&file.0).unwrap();
    });
}

/// Core finds a damaged row and decides what it means. The adapter only must not hide it.
#[test]
fn a_damaged_sqlite_row_is_loaded_like_any_other() {
    let file = TemporaryFile::new();
    let store = SqliteReplica::open(&file.0).unwrap();
    let connection = rusqlite::Connection::open(&file.0).unwrap();
    connection
        .execute_batch(
            "INSERT INTO heads VALUES ('a', '1', 'head');
             INSERT INTO rows VALUES ('a', 'item', 'i', x'FFFE00');",
        )
        .unwrap();

    let account_id = crate::AccountId::from("a");
    let loaded = now(store.invoke(ReplicaPersistenceRequest::Load { account_id })).unwrap();

    let ReplicaPersistenceResponse::Loaded { rows, .. } = loaded else {
        panic!("a load answers with rows");
    };
    assert_eq!(rows.len(), 1);
    assert_eq!((rows[0].id.as_str(), rows[0].payload.as_str()), ("i", ""));
}

#[test]
fn a_deleted_row_is_gone_from_the_sqlite_file() {
    let file = TemporaryFile::new();
    let store = SqliteReplica::open(&file.0).unwrap();
    let written = "what the row said".repeat(1_000);
    let contains = || {
        let bytes = std::fs::read(&file.0).unwrap();
        bytes.windows(17).any(|part| part == b"what the row said")
    };
    let commit = |expected: Option<&str>, mark: &str, rows: serde_json::Value| {
        let mut commit = serde_json::json!({
            "accountId": "a", "expectedMark": expected,
            "head": { "mark": mark, "payload": "head" }, "put": [], "delete": []
        });
        commit
            .as_object_mut()
            .unwrap()
            .extend(rows.as_object().unwrap().clone());
        let request = serde_json::json!({ "type": "commit", "commit": commit });
        now(store.invoke(serde_json::from_value(request).unwrap())).unwrap();
    };
    commit(
        None,
        "1",
        serde_json::json!({ "put": [{ "kind": "item", "id": "i", "payload": written }] }),
    );
    assert!(contains());

    commit(
        Some("1"),
        "2",
        serde_json::json!({ "delete": [{ "kind": "item", "id": "i" }] }),
    );

    assert!(!contains());
}
