//! The shared Core with its native parts, and its life from the start of the app to its end.

use crate::{
    device_lease::{DeviceLeaseMode, NativeDeviceLease},
    http::NativeHttpExecutor,
    local_databases::NativeLocalDatabases,
    object_storage::NativeObjectStorage,
    storage::{DeviceSecrets, NativePlatformStorage, OpenedStorage},
    storage_gate::{Gated, StorageGate},
    NativeHttpClient,
};
use bittery_client_core::{
    AuthClientConfig, Runtime, RuntimeError, RuntimeErrorCode, RuntimeRequest,
};
use std::{path::Path, sync::Arc};
use tokio::{sync::watch, task::JoinHandle};

type RuntimeRunner = JoinHandle<Result<(), RuntimeError>>;

/// What a Runtime still answers when its databases cannot be read.
pub fn works_without_storage(request: &RuntimeRequest) -> bool {
    matches!(
        request,
        RuntimeRequest::Wipe | RuntimeRequest::InspectLocalData | RuntimeRequest::ResetLocalData
    )
}

/// Owns the process Runtime and drives its futures. Whoever talks to `core` owns only its calls.
/// The application must await `shutdown` before retiring this owner.
pub struct NativeRuntime {
    core: Arc<Runtime>,
    runners: std::sync::Mutex<Option<Vec<RuntimeRunner>>>,
    shutdown_result: watch::Sender<Option<Result<(), RuntimeError>>>,
    startup_error: Option<RuntimeError>,
    databases: Arc<NativeLocalDatabases>,
    gate: StorageGate,
}

impl NativeRuntime {
    /// Everything of the Runtime lies in `directory`. Databases that cannot be read are no failure here:
    /// the Runtime then answers `startup_error`, and only a reset or a Wipe is possible.
    pub async fn open(
        directory: impl AsRef<Path>,
        secrets: Arc<dyn DeviceSecrets>,
        config: AuthClientConfig,
    ) -> Result<Self, RuntimeError> {
        Self::open_with_client(directory, secrets, config, NativeHttpClient::new()?).await
    }

    pub async fn open_with_client(
        directory: impl AsRef<Path>,
        secrets: Arc<dyn DeviceSecrets>,
        config: AuthClientConfig,
        client: NativeHttpClient,
    ) -> Result<Self, RuntimeError> {
        let directory = directory.as_ref().to_path_buf();
        let storage_directory = directory.clone();
        let (platform, device_lease) = tokio::task::spawn_blocking(move || {
            let directory = storage_directory;
            create_private_directory(&directory).map_err(|_| storage_unavailable())?;
            let device_lease = NativeDeviceLease::try_acquire(&directory, DeviceLeaseMode::Shared)?
                .ok_or_else(storage_unavailable)?;
            Ok::<_, RuntimeError>((
                NativePlatformStorage::open(directory.join("platform.sqlite"), secrets),
                device_lease,
            ))
        })
        .await
        .map_err(|_| storage_unavailable())??;
        let mut startup_error = platform.as_ref().err().cloned();
        let gate = StorageGate::default();
        let databases = NativeLocalDatabases::new(&directory, device_lease, gate.clone())?;
        let databases = Arc::new(databases);
        let platform = Arc::new(Gated {
            gate: gate.clone(),
            storage: Arc::new(OpenedStorage(platform)),
        });
        let replica = Arc::new(Gated {
            gate: gate.clone(),
            storage: databases.replica.clone(),
        });
        let http = Arc::new(NativeHttpExecutor::with_client(client.clone()));
        let core = Runtime::with_configured_serialized_executors(replica, platform, http, config);
        client.use_routes(&core);
        core.install_local_databases(databases.clone());
        core.install_object_storage(Arc::new(NativeObjectStorage::new(&directory, client)));
        if startup_error.is_none() {
            startup_error = core.open().await.err();
        }
        let mut runners = Vec::new();
        if startup_error.is_none() {
            let background = core.clone();
            runners.push(tokio::spawn(async move {
                background.run_background_work().await;
                Ok(())
            }));
        }
        Ok(Self {
            core,
            runners: std::sync::Mutex::new(Some(runners)),
            shutdown_result: watch::channel(None).0,
            startup_error,
            databases,
            gate,
        })
    }

    pub fn core(&self) -> &Arc<Runtime> {
        &self.core
    }

    pub fn startup_error(&self) -> Option<&RuntimeError> {
        self.startup_error.as_ref()
    }

    /// For a system that ends an app which sleeps with a lock on a shared file. Waits until nothing uses
    /// the databases and lets other processes at them. Whatever wants to store something waits then.
    pub async fn sleep(&self) -> Result<(), RuntimeError> {
        self.gate.sleep(|| self.databases.release()).await
    }

    /// Fails when another process has replaced the databases meanwhile, or still does. Then this Runtime
    /// knows too much that is gone, and only a new one can show what is stored now.
    pub async fn wake(&self) -> Result<(), RuntimeError> {
        self.gate.wake(self.databases.take_back()).await
    }

    pub async fn shutdown(&self) -> Result<(), RuntimeError> {
        let mut completion = self.shutdown_result.subscribe();
        self.start_shutdown();
        loop {
            if let Some(result) = completion.borrow_and_update().clone() {
                return result;
            }
            completion
                .changed()
                .await
                .map_err(|_| storage_unavailable())?;
        }
    }

    fn start_shutdown(&self) {
        let Some(runners) = self
            .runners
            .lock()
            .expect("Native runner ownership poisoned")
            .take()
        else {
            return;
        };
        let core = self.core.clone();
        let databases = self.databases.clone();
        let gate = self.gate.clone();
        let completion = self.shutdown_result.clone();
        // A single owned job outlives a dropped shutdown waiter and the original Tokio executor.
        // Keep all capability guards until Core retires its work; never abort accepted work here.
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let executor = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|_| storage_unavailable())?;
                executor.block_on(async {
                    if gate.wake(databases.take_back()).await.is_err() {
                        gate.give_up().await;
                    }
                    core.close().await;
                    let mut failure = None;
                    for runner in runners {
                        match runner.await {
                            Ok(Ok(())) => {}
                            Ok(Err(error)) => {
                                failure.get_or_insert(error);
                            }
                            Err(_) => {
                                failure.get_or_insert(RuntimeError {
                                    code: RuntimeErrorCode::InvariantViolation,
                                    message: "Native Runtime scheduling task failed".into(),
                                    team_page_problem: None,
                                });
                            }
                        }
                    }
                    databases.release()?;
                    failure.map_or(Ok(()), Err)
                })
            }))
            .unwrap_or_else(|_| {
                Err(RuntimeError {
                    code: RuntimeErrorCode::InvariantViolation,
                    message: "Native Runtime shutdown failed".into(),
                    team_page_problem: None,
                })
            });
            completion.send_replace(Some(result));
        });
    }
}

impl Drop for NativeRuntime {
    fn drop(&mut self) {
        self.start_shutdown();
    }
}

fn storage_unavailable() -> RuntimeError {
    RuntimeError {
        code: RuntimeErrorCode::StorageUnavailable,
        message: "Native Runtime storage is unavailable".into(),
        team_page_problem: None,
    }
}

/// Other people with an account on the same computer cannot look into it, also when it is there already.
fn create_private_directory(directory: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(directory)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn only_the_person_can_look_into_the_directory() {
        use std::os::unix::fs::PermissionsExt;
        let parent = tempfile::tempdir().unwrap();
        let directory = parent.path().join("runtime");
        for is_there in [false, true] {
            if is_there {
                let open = std::fs::Permissions::from_mode(0o755);
                std::fs::set_permissions(&directory, open).unwrap();
            }
            create_private_directory(&directory).unwrap();
            let mode = std::fs::metadata(&directory).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700, "{is_there}");
        }
    }
    use bittery_client_core::{
        ClientPlatform, ObservationRequest, ObservationSink, RuntimeProjection, SecretString,
    };

    struct NoSecrets;

    impl DeviceSecrets for NoSecrets {
        fn get(&self, _key: &str) -> Result<Option<SecretString>, RuntimeError> {
            Ok(None)
        }
        fn set(&self, _key: &str, _value: &str) -> Result<(), RuntimeError> {
            Ok(())
        }
        fn delete(&self, _key: &str) -> Result<(), RuntimeError> {
            Ok(())
        }
        fn delete_prefix(&self, _prefix: &str) -> Result<(), RuntimeError> {
            Ok(())
        }
    }

    struct Unseen;

    impl ObservationSink for Unseen {
        fn publish(&self, _projection: RuntimeProjection) {}
        fn retract(&self) {}
    }

    fn config() -> AuthClientConfig {
        AuthClientConfig::new(
            "native-assembly-test".into(),
            ClientPlatform::Desktop,
            "test".into(),
        )
        .unwrap()
    }

    #[test]
    fn dropped_owner_drains_after_its_original_executor_has_stopped() {
        let directory = tempfile::tempdir().unwrap();
        let executor = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let native = executor
            .block_on(NativeRuntime::open(
                directory.path(),
                Arc::new(NoSecrets),
                config(),
            ))
            .unwrap();
        let core = native.core().clone();
        let mut completion = native.shutdown_result.subscribe();
        drop(executor);
        drop(native);
        let waiter = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        waiter.block_on(async {
            tokio::time::timeout(std::time::Duration::from_secs(3), async {
                loop {
                    if let Some(result) = completion.borrow_and_update().clone() {
                        // The stopped original executor cancelled its scheduling tasks; cleanup
                        // must finish and report that failure, rather than wait forever or lie.
                        assert_eq!(
                            result.unwrap_err().code,
                            RuntimeErrorCode::InvariantViolation
                        );
                        break;
                    }
                    completion.changed().await.unwrap();
                }
            })
            .await
            .unwrap();
        });
        let error = core
            .observe(
                ObservationRequest::RuntimeStatus { account_id: None },
                Arc::new(Unseen),
            )
            .err()
            .unwrap();
        assert_eq!(error.code, RuntimeErrorCode::RuntimeClosed);
        assert!(
            NativeDeviceLease::try_acquire(directory.path(), DeviceLeaseMode::Exclusive)
                .unwrap()
                .is_some()
        );
    }
}
