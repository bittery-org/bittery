//! The SQLite files of the Runtime. Core decides when they open, when nobody else may use them and
//! when they are replaced.

use crate::{
    device_lease::{DeviceLeaseMode, NativeDeviceLease},
    storage_gate::StorageGate,
};
use async_trait::async_trait;
use bittery_client_core::{LocalDatabases, RuntimeError, RuntimeErrorCode, SqliteReplica};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

/// How long a return waits for a reset in another process.
const RESET_TAKES: Duration = Duration::from_secs(5);
const LOOK_AGAIN: Duration = Duration::from_millis(100);

struct Held {
    /// `None` while the app sleeps and after the end.
    lease: Option<NativeDeviceLease>,
    /// How often the databases had been replaced when this Runtime opened them.
    replacements: u64,
}

pub(crate) struct NativeLocalDatabases {
    directory: PathBuf,
    /// Shared with other processes while the Runtime lives, exclusive during a reset.
    held: Mutex<Held>,
    gate: StorageGate,
    pub(crate) replica: Arc<SqliteReplica>,
}

impl NativeLocalDatabases {
    pub(crate) fn new(
        directory: &Path,
        lease: NativeDeviceLease,
        gate: StorageGate,
    ) -> Result<Self, RuntimeError> {
        let replacements = lease.replacements()?;
        Ok(Self {
            directory: directory.to_path_buf(),
            held: Mutex::new(Held {
                lease: Some(lease),
                replacements,
            }),
            gate,
            replica: Arc::new(SqliteReplica::closed(directory.join("replica.sqlite"))),
        })
    }

    /// Lets other processes in, also one that wants them alone. Only while nobody uses the databases.
    pub(crate) fn release(&self) -> Result<(), RuntimeError> {
        self.held.lock().map_err(|_| unavailable())?.lease.take();
        Ok(())
    }

    /// Answers whether the databases are still the ones that this Runtime opened.
    pub(crate) async fn take_back(&self) -> Result<bool, RuntimeError> {
        let mut waited = Duration::ZERO;
        let lease = loop {
            let shared = NativeDeviceLease::try_acquire(&self.directory, DeviceLeaseMode::Shared)?;
            match shared {
                Some(lease) => break lease,
                None if waited >= RESET_TAKES => return Err(unavailable()),
                None => tokio::time::sleep(LOOK_AGAIN).await,
            }
            waited += LOOK_AGAIN;
        };
        let mut held = self.held.lock().map_err(|_| unavailable())?;
        if lease.replacements()? != held.replacements {
            return Ok(false);
        }
        held.lease = Some(lease);
        Ok(true)
    }

    fn acquire(&self, mode: DeviceLeaseMode) -> Result<(), RuntimeError> {
        let mut held = self.held.lock().map_err(|_| unavailable())?;
        held.lease.take();
        let lease = NativeDeviceLease::try_acquire(&self.directory, mode)?;
        let lease = lease.ok_or_else(unavailable)?;
        held.replacements = lease.replacements()?;
        held.lease = Some(lease);
        Ok(())
    }
}

#[async_trait]
impl LocalDatabases for NativeLocalDatabases {
    async fn open(&self) -> Result<(), RuntimeError> {
        let _awake = self.gate.enter().await?;
        self.acquire(DeviceLeaseMode::Shared)?;
        self.replica.reopen()
    }

    async fn claim(&self) -> Result<(), RuntimeError> {
        let _awake = self.gate.enter().await?;
        self.acquire(DeviceLeaseMode::Exclusive)
    }

    async fn recreate(&self) -> Result<(), RuntimeError> {
        let _awake = self.gate.enter().await?;
        {
            // First, so that whoever sleeps notices it, even if this process ends in the middle.
            let held = self.held.lock().map_err(|_| unavailable())?;
            let lease = held.lease.as_ref().ok_or_else(unavailable)?;
            lease.count_replacement()?;
        }
        self.replica.recreate()
    }
}

fn unavailable() -> RuntimeError {
    RuntimeError {
        code: RuntimeErrorCode::StorageUnavailable,
        message: "Native local data is unavailable".into(),
        team_page_problem: None,
    }
}
