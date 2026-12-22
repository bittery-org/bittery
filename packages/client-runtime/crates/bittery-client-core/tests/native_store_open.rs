//! Native stores refuse databases they do not own, before writing or stamping anything.
#![cfg(not(target_arch = "wasm32"))]

use bittery_client_core::{
    RuntimeErrorCode, SqliteAttachmentArtifactStore, SqliteReplica, SqliteVaultImageArtifactStore,
};
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
};

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "bittery-profile-inventory-{}",
            bittery_crypto_core::generate_uuid()
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn database_bytes(path: &Path) -> (Vec<u8>, Option<Vec<u8>>) {
    let mut wal_path = path.as_os_str().to_os_string();
    wal_path.push("-wal");
    let wal = match std::fs::read(PathBuf::from(wal_path)) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => panic!("could not capture the database WAL: {error}"),
    };
    (std::fs::read(path).unwrap(), wal)
}

#[test]
fn native_owners_refuse_unversioned_unknown_table_without_adopting_or_writing() {
    for (owner, error_code) in [
        ("replica", RuntimeErrorCode::StorageUnavailable),
        ("attachment", RuntimeErrorCode::InvariantViolation),
        ("vault-image", RuntimeErrorCode::StorageUnavailable),
    ] {
        let directory = TestDirectory::new();
        let path = directory.0.join("unversioned.sqlite");
        {
            let raw = rusqlite::Connection::open(&path).unwrap();
            raw.execute_batch("CREATE TABLE sqliteXforeign (payload BLOB NOT NULL);")
                .unwrap();
            raw.execute(
                "INSERT INTO sqliteXforeign (payload) VALUES (?1)",
                [b"unversioned-retained-evidence".as_slice()],
            )
            .unwrap();
        }
        let before = database_bytes(&path);

        let result = match owner {
            "replica" => SqliteReplica::open(&path).map(drop),
            "attachment" => SqliteAttachmentArtifactStore::open(&path).map(drop),
            "vault-image" => SqliteVaultImageArtifactStore::open(&path).map(drop),
            _ => unreachable!(),
        };

        assert!(
            database_bytes(&path) == before,
            "{owner} must preserve the unversioned database and optional WAL"
        );
        let error = result.expect_err("an unknown schema cannot be adopted as an empty database");
        assert_eq!(error.code, error_code, "{owner}");
    }
}

#[test]
fn replica_open_refuses_view_only_unversioned_database_without_writes() {
    let directory = TestDirectory::new();
    let path = directory.0.join("view-only.sqlite");
    {
        let raw = rusqlite::Connection::open(&path).unwrap();
        raw.execute_batch("CREATE VIEW foreign_view AS SELECT 'retained' AS payload;")
            .unwrap();
    }
    let before = database_bytes(&path);

    let result = SqliteReplica::open(&path).map(drop);

    assert!(
        database_bytes(&path) == before,
        "Replica open must preserve the foreign view, database stamps, and optional WAL"
    );
    let error = result.expect_err("a view-only database is not an empty Replica destination");
    assert_eq!(error.code, RuntimeErrorCode::StorageUnavailable);
}
