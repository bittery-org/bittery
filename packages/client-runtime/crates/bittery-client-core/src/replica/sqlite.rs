//! The local store in one SQLite file. It compares one mark and writes; Core decides the rest.
use super::{
    rows::{ReplicaCommit, RowKind, StoredHead, StoredRow},
    ReplicaPersistence, ReplicaPersistenceRequest, ReplicaPersistenceResponse,
    SerializedReplicaExecutor,
};
use crate::{sqlite_file::SqliteFile, AccountId, RuntimeError, RuntimeErrorCode};
use async_trait::async_trait;
use rusqlite::{
    params, types::ValueRef, Connection, OptionalExtension, Transaction, TransactionBehavior,
};
use std::path::Path;

pub(crate) const APPLICATION_ID: i32 = 0x4254_5259; // BTRY
/// Every other version is refused. The person resets their local data then.
pub(crate) const PHYSICAL_VERSION: i32 = 3;
pub(crate) const SCHEMA: &str = "
CREATE TABLE heads (
    account_id TEXT PRIMARY KEY NOT NULL,
    mark TEXT NOT NULL,
    payload TEXT NOT NULL
);
CREATE TABLE rows (
    account_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    id TEXT NOT NULL,
    payload TEXT NOT NULL,
    PRIMARY KEY (account_id, kind, id)
);";

/// Hosts choose where the file is. What is in it stays private to this adapter.
pub struct SqliteReplica {
    file: SqliteFile,
}

impl SqliteReplica {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, RuntimeError> {
        let store = Self::closed(path);
        store.reopen()?;
        Ok(store)
    }

    /// A store whose database `reopen` or `recreate` opens later.
    pub fn closed(path: impl AsRef<Path>) -> Self {
        Self {
            file: SqliteFile::closed(path, prepare),
        }
    }

    pub fn reopen(&self) -> Result<(), RuntimeError> {
        self.file.open()
    }

    pub fn recreate(&self) -> Result<(), RuntimeError> {
        self.file.recreate()
    }

    fn invoke_sync(
        &self,
        request: ReplicaPersistenceRequest,
    ) -> Result<ReplicaPersistenceResponse, RuntimeError> {
        let mut connection = self.file.connection()?;
        // Another process may write as well. Whoever reads first and writes then would fail instead of
        // waiting for it.
        let behavior = match &request {
            ReplicaPersistenceRequest::Load { .. } | ReplicaPersistenceRequest::LoadHead { .. } => {
                TransactionBehavior::Deferred
            }
            ReplicaPersistenceRequest::Commit { .. }
            | ReplicaPersistenceRequest::DeleteAccount { .. }
            | ReplicaPersistenceRequest::WipeDevice => TransactionBehavior::Immediate,
        };
        let transaction = connection.transaction_with_behavior(behavior);
        let transaction = transaction.map_err(unavailable)?;
        let response = match request {
            ReplicaPersistenceRequest::Load { account_id } => load(&transaction, &account_id),
            ReplicaPersistenceRequest::LoadHead { account_id } => {
                load_head(&transaction, &account_id)
                    .map(|head| ReplicaPersistenceResponse::LoadedHead { head })
            }
            ReplicaPersistenceRequest::Commit { commit: request } => commit(&transaction, &request)
                .map(|applied| ReplicaPersistenceResponse::Committed { applied }),
            ReplicaPersistenceRequest::DeleteAccount { account_id } => ["rows", "heads"]
                .iter()
                .try_for_each(|table| {
                    let delete = format!("DELETE FROM {table} WHERE account_id = ?1");
                    transaction.execute(&delete, [account_id.as_str()])?;
                    Ok(())
                })
                .map(|()| ReplicaPersistenceResponse::Deleted),
            ReplicaPersistenceRequest::WipeDevice => transaction
                .execute_batch("DELETE FROM rows; DELETE FROM heads;")
                .map(|()| ReplicaPersistenceResponse::Deleted),
        }
        .map_err(unavailable)?;
        transaction.commit().map_err(unavailable)?;
        Ok(response)
    }
}

fn prepare(mut connection: Connection) -> Result<Connection, RuntimeError> {
    // SQLite would otherwise keep the bytes of deleted rows in the file.
    connection
        .pragma_update(None, "secure_delete", true)
        .map_err(unavailable)?;
    // Two processes may create it at the same time.
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate);
    let transaction = transaction.map_err(unavailable)?;
    let stamp = |name| transaction.pragma_query_value(None, name, |row| row.get::<_, i32>(0));
    let stamps = (
        stamp("application_id").map_err(unavailable)?,
        stamp("user_version").map_err(unavailable)?,
    );
    if stamps == (0, 0) {
        // A file that is not empty belongs to somebody else.
        crate::sqlite_schema::validate(&transaction, "").map_err(|_| foreign())?;
        transaction.execute_batch(SCHEMA).map_err(unavailable)?;
        transaction
            .pragma_update(None, "application_id", APPLICATION_ID)
            .and_then(|()| transaction.pragma_update(None, "user_version", PHYSICAL_VERSION))
            .map_err(unavailable)?;
    } else if stamps != (APPLICATION_ID, PHYSICAL_VERSION) {
        return Err(foreign());
    }
    crate::sqlite_schema::validate(&transaction, SCHEMA).map_err(|_| foreign())?;
    transaction.commit().map_err(unavailable)?;
    Ok(connection)
}

/// A damaged value counts as empty text, so that Core sees the row and decides.
fn text(value: ValueRef<'_>) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn load_head(
    transaction: &Transaction<'_>,
    account_id: &AccountId,
) -> rusqlite::Result<Option<StoredHead>> {
    transaction
        .query_row(
            "SELECT mark, payload FROM heads WHERE account_id = ?1",
            [account_id.as_str()],
            |row| {
                Ok(StoredHead {
                    mark: text(row.get_ref(0)?),
                    payload: text(row.get_ref(1)?),
                })
            },
        )
        .optional()
}

fn load(
    transaction: &Transaction<'_>,
    account_id: &AccountId,
) -> rusqlite::Result<ReplicaPersistenceResponse> {
    let head = load_head(transaction, account_id)?;
    let rows = transaction
        .prepare("SELECT kind, id, payload FROM rows WHERE account_id = ?1 ORDER BY kind, id")?
        .query_map([account_id.as_str()], |row| {
            let kind = kind_from(&text(row.get_ref(0)?));
            let (id, payload) = (text(row.get_ref(1)?), text(row.get_ref(2)?));
            Ok(kind.map(|kind| StoredRow { kind, id, payload }))
        })?
        .filter_map(Result::transpose)
        .collect::<rusqlite::Result<_>>()?;
    Ok(ReplicaPersistenceResponse::Loaded { head, rows })
}

fn commit(transaction: &Transaction<'_>, commit: &ReplicaCommit) -> rusqlite::Result<bool> {
    let account_id = commit.account_id.as_str();
    let mark = transaction
        .query_row(
            "SELECT mark FROM heads WHERE account_id = ?1",
            [account_id],
            |row| Ok(text(row.get_ref(0)?)),
        )
        .optional()?;
    if mark != commit.expected_mark {
        return Ok(false);
    }
    transaction.execute(
        "INSERT OR REPLACE INTO heads (account_id, mark, payload) VALUES (?1, ?2, ?3)",
        params![account_id, commit.head.mark, commit.head.payload],
    )?;
    let mut put = transaction.prepare(
        "INSERT OR REPLACE INTO rows (account_id, kind, id, payload) VALUES (?1, ?2, ?3, ?4)",
    )?;
    for row in &commit.put {
        put.execute(params![
            account_id,
            kind_name(row.kind),
            row.id,
            row.payload
        ])?;
    }
    let mut delete =
        transaction.prepare("DELETE FROM rows WHERE account_id = ?1 AND kind = ?2 AND id = ?3")?;
    for key in &commit.delete {
        delete.execute(params![account_id, kind_name(key.kind), key.id])?;
    }
    Ok(true)
}

fn kind_name(kind: RowKind) -> &'static str {
    match kind {
        RowKind::Vault => "vault",
        RowKind::Item => "item",
        RowKind::Operation => "operation",
        RowKind::DeviceNotes => "deviceNotes",
    }
}

fn kind_from(name: &str) -> Option<RowKind> {
    [
        RowKind::Vault,
        RowKind::Item,
        RowKind::Operation,
        RowKind::DeviceNotes,
    ]
    .into_iter()
    .find(|kind| kind_name(*kind) == name)
}

fn unavailable(_: impl std::fmt::Display) -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::StorageUnavailable,
        "the local database is unavailable",
    )
}

fn foreign() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::StorageUnavailable,
        "the local database has another layout",
    )
}

#[async_trait]
impl ReplicaPersistence for SqliteReplica {
    async fn invoke(
        &self,
        request: ReplicaPersistenceRequest,
    ) -> Result<ReplicaPersistenceResponse, RuntimeError> {
        self.invoke_sync(request)
    }
}

#[async_trait]
impl SerializedReplicaExecutor for SqliteReplica {
    async fn invoke(&self, request_json: String) -> Result<String, RuntimeError> {
        let request = serde_json::from_str(&request_json).map_err(unavailable)?;
        serde_json::to_string(&self.invoke_sync(request)?).map_err(unavailable)
    }
}
