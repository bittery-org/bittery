//! The SQLite files of the Runtime. Core decides when they open, when nobody else may use them and
//! when they are replaced.

use super::device_lease::{DeviceLeaseMode, NativeDeviceLease};
use async_trait::async_trait;
use bittery_client_core::{
    LocalDatabases, RuntimeError, RuntimeErrorCode, SqliteAttachmentArtifactStore, SqliteReplica,
    SqliteVaultImageArtifactStore,
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

pub(super) struct NativeLocalDatabases {
    directory: PathBuf,
    /// Shared with other processes while the Runtime lives, exclusive during a reset.
    lease: Mutex<Option<NativeDeviceLease>>,
    pub(super) replica: Arc<SqliteReplica>,
    pub(super) artifacts: Arc<SqliteAttachmentArtifactStore>,
    pub(super) images: Arc<SqliteVaultImageArtifactStore>,
}

impl NativeLocalDatabases {
    pub(super) fn new(directory: &Path, lease: NativeDeviceLease) -> Self {
        Self {
            directory: directory.to_path_buf(),
            lease: Mutex::new(Some(lease)),
            replica: Arc::new(SqliteReplica::closed(directory.join("replica.sqlite"))),
            artifacts: Arc::new(SqliteAttachmentArtifactStore::closed(
                directory.join("attachments.sqlite"),
            )),
            images: Arc::new(SqliteVaultImageArtifactStore::closed(
                directory.join("vault-images.sqlite"),
            )),
        }
    }

    /// Lets other processes in again. Only after Core has stopped using the databases.
    pub(super) fn release(&self) -> Result<(), RuntimeError> {
        self.lease.lock().map_err(|_| unavailable())?.take();
        Ok(())
    }

    fn acquire(&self, mode: DeviceLeaseMode) -> Result<(), RuntimeError> {
        let mut lease = self.lease.lock().map_err(|_| unavailable())?;
        lease.take();
        *lease = NativeDeviceLease::try_acquire(&self.directory, mode)?;
        if lease.is_none() {
            return Err(unavailable());
        }
        Ok(())
    }
}

#[async_trait]
impl LocalDatabases for NativeLocalDatabases {
    async fn open(&self) -> Result<(), RuntimeError> {
        self.acquire(DeviceLeaseMode::Shared)?;
        self.replica.reopen()?;
        self.artifacts.reopen()?;
        self.images.reopen()
    }

    async fn claim(&self) -> Result<(), RuntimeError> {
        self.acquire(DeviceLeaseMode::Exclusive)
    }

    async fn recreate(&self) -> Result<(), RuntimeError> {
        self.replica.recreate()?;
        self.artifacts.recreate()?;
        self.images.recreate()
    }
}

fn unavailable() -> RuntimeError {
    RuntimeError {
        code: RuntimeErrorCode::StorageUnavailable,
        message: "Native local data is unavailable".into(),
        team_page_problem: None,
    }
}
