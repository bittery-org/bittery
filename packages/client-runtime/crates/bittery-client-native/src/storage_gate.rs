//! Stands before the databases of the Runtime. While the app sleeps nobody passes, and this process holds
//! no lock on a file that others share: iOS ends an app that does.

use async_trait::async_trait;
use bittery_client_core::{
    RuntimeError, RuntimeErrorCode, SerializedPlatformStorageExecutor, SerializedReplicaExecutor,
};
use std::{future::Future, sync::Arc};
use tokio::sync::{Mutex, OwnedRwLockWriteGuard, RwLock};
use zeroize::Zeroizing;

/// What lies behind it is not what this Runtime has opened any more.
#[derive(Default)]
struct IsReplaced(bool);

#[derive(Clone, Default)]
pub(crate) struct StorageGate {
    door: Arc<RwLock<IsReplaced>>,
    /// There while the app sleeps.
    asleep: Arc<Mutex<Option<OwnedRwLockWriteGuard<IsReplaced>>>>,
}

impl StorageGate {
    /// Waits while the app sleeps. It does not sleep as long as somebody has this.
    pub(crate) async fn enter(&self) -> Result<impl Send + 'static, RuntimeError> {
        let door = self.door.clone().read_owned().await;
        if door.0 {
            return Err(replaced());
        }
        Ok(door)
    }

    /// Work that has begun comes to its end behind the door, also when nobody waits for it any more.
    async fn pass<T: Send + 'static>(
        &self,
        work: impl Future<Output = Result<T, RuntimeError>> + Send + 'static,
    ) -> Result<T, RuntimeError> {
        let door = self.enter().await?;
        let work = tokio::spawn(async move {
            let _door = door;
            work.await
        });
        work.await.map_err(|_| replaced())?
    }

    /// Comes back once nobody uses the databases. `release` then gives up what others wait for.
    pub(crate) async fn sleep(
        &self,
        release: impl FnOnce() -> Result<(), RuntimeError>,
    ) -> Result<(), RuntimeError> {
        let mut asleep = self.asleep.lock().await;
        if asleep.is_some() {
            return Ok(());
        }
        let door = self.door.clone().write_owned().await;
        release()?;
        *asleep = Some(door);
        Ok(())
    }

    /// `take_back` says whether everything is still what it was. If not, nobody passes any more.
    pub(crate) async fn wake(
        &self,
        take_back: impl Future<Output = Result<bool, RuntimeError>>,
    ) -> Result<(), RuntimeError> {
        let mut asleep = self.asleep.lock().await;
        let Some(door) = asleep.as_mut() else {
            return Ok(());
        };
        let is_same = take_back.await?;
        door.0 = !is_same;
        *asleep = None;
        if is_same {
            Ok(())
        } else {
            Err(replaced())
        }
    }

    /// The Runtime ends. Whoever still waits is refused, because the databases may belong to others now.
    pub(crate) async fn give_up(&self) {
        if let Some(mut door) = self.asleep.lock().await.take() {
            door.0 = true;
        }
    }
}

/// Storage that is only reached through the gate.
pub(crate) struct Gated<T> {
    pub(crate) gate: StorageGate,
    pub(crate) storage: Arc<T>,
}

#[async_trait]
impl<T: SerializedReplicaExecutor + 'static> SerializedReplicaExecutor for Gated<T> {
    async fn invoke(&self, request_json: String) -> Result<String, RuntimeError> {
        let storage = self.storage.clone();
        let work = async move { storage.invoke(request_json).await };
        self.gate.pass(work).await
    }
}

#[async_trait]
impl<T: SerializedPlatformStorageExecutor + 'static> SerializedPlatformStorageExecutor
    for Gated<T>
{
    async fn invoke(
        &self,
        request_json: Zeroizing<String>,
    ) -> Result<Zeroizing<String>, RuntimeError> {
        let storage = self.storage.clone();
        let work = async move { storage.invoke(request_json).await };
        self.gate.pass(work).await
    }
}

fn replaced() -> RuntimeError {
    RuntimeError {
        code: RuntimeErrorCode::StorageUnavailable,
        message: "Another process replaced the local data".into(),
        team_page_problem: None,
    }
}
