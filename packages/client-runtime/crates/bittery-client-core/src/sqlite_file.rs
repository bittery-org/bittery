//! One SQLite database file that can be closed, deleted and created again while its owner lives.
use crate::{RuntimeError, RuntimeErrorCode};
use rusqlite::Connection;
use std::{
    ops::{Deref, DerefMut},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
};

type Prepare = fn(Connection) -> Result<Connection, RuntimeError>;

pub(crate) struct SqliteFile {
    path: PathBuf,
    /// Checks the schema of an existing database or creates it in a new one.
    prepare: Prepare,
    connection: Mutex<Option<Connection>>,
}

impl SqliteFile {
    pub(crate) fn closed(path: impl AsRef<Path>, prepare: Prepare) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
            prepare,
            connection: Mutex::new(None),
        }
    }

    pub(crate) fn open(&self) -> Result<(), RuntimeError> {
        let mut connection = self.connection.lock().map_err(|_| unavailable())?;
        if connection.is_none() {
            *connection = Some((self.prepare)(
                Connection::open(&self.path).map_err(|_| unavailable())?,
            )?);
        }
        Ok(())
    }

    /// Never opens the old file, so it also works when that is impossible.
    pub(crate) fn recreate(&self) -> Result<(), RuntimeError> {
        *self.connection.lock().map_err(|_| unavailable())? = None;
        // The database itself goes first. A journal without it can never be applied again.
        for suffix in ["", "-journal", "-wal", "-shm"] {
            let mut path = self.path.clone().into_os_string();
            path.push(suffix);
            match std::fs::remove_file(PathBuf::from(path)) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => return Err(unavailable()),
            }
        }
        self.open()
    }

    pub(crate) fn connection(&self) -> Result<OpenConnection<'_>, RuntimeError> {
        let connection = self.connection.lock().map_err(|_| unavailable())?;
        if connection.is_none() {
            return Err(unavailable());
        }
        Ok(OpenConnection(connection))
    }
}

pub(crate) struct OpenConnection<'a>(MutexGuard<'a, Option<Connection>>);

impl Deref for OpenConnection<'_> {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        self.0.as_ref().expect("the connection was checked")
    }
}

impl DerefMut for OpenConnection<'_> {
    fn deref_mut(&mut self) -> &mut Connection {
        self.0.as_mut().expect("the connection was checked")
    }
}

fn unavailable() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::StorageUnavailable,
        "A local database is unavailable",
    )
}
