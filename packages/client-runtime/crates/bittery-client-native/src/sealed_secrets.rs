//! The secrets of a Device in a file, for a system whose own store holds only a key.

use crate::DeviceSecrets;
use bittery_client_core::{RuntimeError, RuntimeErrorCode, SecretString};
use rusqlite::{Connection, OptionalExtension};
use std::{path::Path, sync::Mutex};
use zeroize::Zeroizing;

/// What seals the secrets of a Device. The system keeps it, and never in the file with them.
pub trait SealingKey: Send + Sync {
    fn seal(&self, plain: Zeroizing<Vec<u8>>) -> Result<Vec<u8>, RuntimeError>;
    /// `None` says that nothing opens this again. The person then signs in anew.
    fn unseal(&self, sealed: Vec<u8>) -> Result<Option<Zeroizing<Vec<u8>>>, RuntimeError>;
    /// Nothing is left that it seals. Whoever can replace the key does so before the next secret, so that
    /// an older copy of the file stays closed.
    fn retire(&self) -> Result<(), RuntimeError> {
        Ok(())
    }
}

/// Everything secret in one file, each value sealed by one key.
pub struct SealedSecrets {
    records: Mutex<Connection>,
    key: Box<dyn SealingKey>,
}

impl SealedSecrets {
    pub fn open(path: &Path, key: Box<dyn SealingKey>) -> Result<Self, RuntimeError> {
        let records = match open_records(path) {
            // Nobody can read it any more, so its secrets count as never stored.
            Err(error) if is_unreadable(&error) => {
                std::fs::remove_file(path).map_err(|_| unavailable())?;
                open_records(path)
            }
            opened => opened,
        };
        Ok(Self {
            records: Mutex::new(records.map_err(|_| unavailable())?),
            key,
        })
    }

    /// For a file whose key is lost. The key in use stays.
    pub fn clear(&self) -> Result<(), RuntimeError> {
        let cleared = self.records()?.execute("DELETE FROM secrets", []);
        cleared.map(|_| ()).map_err(|_| unavailable())
    }

    fn records(&self) -> Result<std::sync::MutexGuard<'_, Connection>, RuntimeError> {
        self.records.lock().map_err(|_| unavailable())
    }
}

fn open_records(path: &Path) -> rusqlite::Result<Connection> {
    let records = Connection::open(path)?;
    records.execute_batch(
        "PRAGMA synchronous = FULL;
        PRAGMA secure_delete = ON;
        CREATE TABLE IF NOT EXISTS secrets (key TEXT PRIMARY KEY NOT NULL, sealed BLOB NOT NULL);",
    )?;
    Ok(records)
}

fn is_unreadable(error: &rusqlite::Error) -> bool {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    matches!(
        error.sqlite_error_code(),
        Some(DatabaseCorrupt | NotADatabase)
    )
}

/// The name goes with the value, so nobody can put one secret in the place of another.
fn named(key: &str, value: &str) -> Zeroizing<Vec<u8>> {
    let mut named = Zeroizing::new(Vec::with_capacity(key.len() + 1 + value.len()));
    named.extend_from_slice(key.as_bytes());
    named.push(0);
    named.extend_from_slice(value.as_bytes());
    named
}

impl DeviceSecrets for SealedSecrets {
    fn get(&self, key: &str) -> Result<Option<SecretString>, RuntimeError> {
        let sealed = self
            .records()?
            .query_row("SELECT sealed FROM secrets WHERE key = ?1", [key], |row| {
                row.get::<_, Vec<u8>>(0)
            })
            .optional()
            .map_err(|_| unavailable())?;
        let Some(sealed) = sealed else {
            return Ok(None);
        };
        // Nothing brings it back, so it counts as never stored.
        let Some(opened) = self.key.unseal(sealed)? else {
            return Ok(None);
        };
        let value = opened.strip_prefix(named(key, "").as_slice());
        let value = value.and_then(|value| std::str::from_utf8(value).ok());
        Ok(Some(value.ok_or_else(unavailable)?.into()))
    }

    fn set(&self, key: &str, value: &str) -> Result<(), RuntimeError> {
        // Held from here on, so that nobody retires the key before its secret is in the file.
        let records = self.records()?;
        let sealed = self.key.seal(named(key, value))?;
        let written = records.execute(
            "INSERT INTO secrets (key, sealed) VALUES (?1, ?2)
            ON CONFLICT(key) DO UPDATE SET sealed = excluded.sealed",
            rusqlite::params![key, sealed],
        );
        written.map(|_| ()).map_err(|_| unavailable())
    }

    fn delete(&self, key: &str) -> Result<(), RuntimeError> {
        let deleted = self
            .records()?
            .execute("DELETE FROM secrets WHERE key = ?1", [key]);
        deleted.map(|_| ()).map_err(|_| unavailable())
    }

    fn delete_prefix(&self, prefix: &str) -> Result<(), RuntimeError> {
        // Compared as bytes, because a key may contain the wildcards of SQL.
        let records = self.records()?;
        let deleted = records.execute(
            "DELETE FROM secrets WHERE
            substr(CAST(key AS BLOB), 1, length(CAST(?1 AS BLOB))) = CAST(?1 AS BLOB)",
            [prefix],
        );
        deleted.map_err(|_| unavailable())?;
        let left = records.query_row("SELECT EXISTS (SELECT 1 FROM secrets)", [], |row| {
            row.get(0)
        });
        match left.map_err(|_| unavailable())? {
            true => Ok(()),
            false => self.key.retire(),
        }
    }
}

fn unavailable() -> RuntimeError {
    RuntimeError {
        code: RuntimeErrorCode::StorageUnavailable,
        message: "The secrets of this Device are unavailable".into(),
        team_page_problem: None,
    }
}
