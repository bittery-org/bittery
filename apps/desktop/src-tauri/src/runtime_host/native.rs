//! The Runtime of this process with its sealed secrets, and what the page may do with it.

use super::connection::RuntimeConnection;
#[cfg(test)]
use crate::keychain::DeviceKey;
use bittery_client_core::{AuthClientConfig, RuntimeError};
use bittery_client_native::{DeviceSecrets, NativeHttpClient, NativeRuntime};
use std::{path::Path, sync::Arc};

#[cfg(test)]
pub(super) async fn open(
    directory: impl AsRef<Path>,
    key: DeviceKey,
    config: AuthClientConfig,
) -> Result<NativeRuntime, RuntimeError> {
    let secrets = Arc::new(key.open(directory.as_ref())?);
    open_with_client(directory, secrets, config, NativeHttpClient::new()?).await
}

pub(super) async fn open_with_client(
    directory: impl AsRef<Path>,
    secrets: Arc<dyn DeviceSecrets>,
    config: AuthClientConfig,
    client: NativeHttpClient,
) -> Result<NativeRuntime, RuntimeError> {
    NativeRuntime::open_with_client(directory, secrets, config, client).await
}

pub(super) fn connection(runtime: &NativeRuntime) -> RuntimeConnection {
    RuntimeConnection::new(runtime.core().clone(), runtime.startup_error().cloned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keychain::tests::TestStore;
    use bittery_client_core::{
        ClientPlatform, ObservationRequest, ObservationSink, RuntimeErrorCode, RuntimeProjection,
        RuntimeResponse,
    };
    use bittery_client_native::{DeviceLeaseMode, NativeDeviceLease};
    use std::sync::Mutex;

    /// The key of a test, the same at every start in this folder.
    fn key(directory: &Path) -> DeviceKey {
        std::fs::create_dir_all(directory).unwrap();
        TestStore::new(directory).key().unwrap()
    }

    #[derive(Default)]
    struct Projections(Mutex<Vec<RuntimeProjection>>);

    impl ObservationSink for Projections {
        fn publish(&self, projection: RuntimeProjection) {
            self.0.lock().unwrap().push(projection);
        }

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

    #[tokio::test]
    async fn an_unreadable_database_is_reported_and_only_a_reset_replaces_it() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("replica.sqlite");
        std::fs::write(&path, b"not a database").unwrap();
        let native = open(directory.path(), key(directory.path()), config())
            .await
            .expect("a failed open still answers the renderer");
        let connection = connection(&native);
        assert_eq!(
            connection
                .observe(
                    "normal".into(),
                    r#"{"type":"runtimeStatus","accountId":null}"#,
                    Arc::new(Projections::default())
                )
                .unwrap_err()
                .code,
            RuntimeErrorCode::StorageUnavailable
        );
        let request = |request: &'static str| {
            let (heard, answer) = tokio::sync::oneshot::channel();
            let deliver = move |answer: String, _| heard.send(answer).unwrap();
            let pending = connection
                .request(request.into(), request, deliver)
                .unwrap();
            async move {
                pending.await;
                serde_json::from_str::<bittery_client_core::RuntimeOutcome>(&answer.await.unwrap())
                    .unwrap()
            }
        };
        // Another process may still accept work, so nothing is touched.
        let other = NativeDeviceLease::try_acquire(directory.path(), DeviceLeaseMode::Shared)
            .unwrap()
            .unwrap();
        assert!(matches!(
            request(r#"{"type":"resetLocalData"}"#).await,
            bittery_client_core::RuntimeOutcome::Failed(_)
        ));
        assert_eq!(std::fs::read(&path).unwrap(), b"not a database");
        drop(other);
        assert!(matches!(
            request(r#"{"type":"resetLocalData"}"#).await,
            bittery_client_core::RuntimeOutcome::Succeeded(RuntimeResponse::LocalDataReset)
        ));
        native.shutdown().await.unwrap();

        let reopened = open(directory.path(), key(directory.path()), config())
            .await
            .unwrap();
        assert!(reopened.startup_error().is_none());
        reopened.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn dropped_native_owner_retires_core_while_renderer_connection_survives() {
        let directory = tempfile::tempdir().unwrap();
        let native = open(directory.path(), key(directory.path()), config())
            .await
            .unwrap();
        let connection = connection(&native);
        drop(native);
        tokio::time::timeout(std::time::Duration::from_secs(3), async {
            loop {
                if let Some(maintenance) =
                    NativeDeviceLease::try_acquire(directory.path(), DeviceLeaseMode::Exclusive)
                        .unwrap()
                {
                    let error = connection
                        .observe(
                            "retired-owner".into(),
                            &serde_json::to_string(&ObservationRequest::RuntimeStatus {
                                account_id: None,
                            })
                            .unwrap(),
                            Arc::new(Projections::default()),
                        )
                        .unwrap_err();
                    assert_eq!(error.code, RuntimeErrorCode::RuntimeClosed);
                    drop(maintenance);
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("Native owner Drop must drain Core and release maintenance exclusion");
    }

    #[tokio::test]
    async fn maintenance_excludes_normal_open_before_any_sqlite_creation() {
        let directory = tempfile::tempdir().unwrap();
        let maintenance =
            NativeDeviceLease::try_acquire(directory.path(), DeviceLeaseMode::Exclusive)
                .unwrap()
                .unwrap();
        assert!(matches!(
            open(directory.path(), key(directory.path()), config()).await,
            Err(RuntimeError {
                code: RuntimeErrorCode::StorageUnavailable,
                ..
            })
        ));
        assert!(!directory.path().join("replica.sqlite").exists());
        drop(maintenance);
        let native = open(directory.path(), key(directory.path()), config())
            .await
            .unwrap();
        assert!(
            NativeDeviceLease::try_acquire(directory.path(), DeviceLeaseMode::Exclusive)
                .unwrap()
                .is_none()
        );
        native.shutdown().await.unwrap();
        assert!(
            NativeDeviceLease::try_acquire(directory.path(), DeviceLeaseMode::Exclusive)
                .unwrap()
                .is_some()
        );
    }

    #[tokio::test]
    async fn real_sqlite_owner_survives_renderer_detach_and_reopens_after_shutdown() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("runtime");
        let native = open(&path, key(&path), config()).await.unwrap();
        let first = connection(&native);
        first.close();

        let second = connection(&native);
        let projections = Arc::new(Projections::default());
        second
            .observe(
                "catalog".into(),
                r#"{"type":"runtimeStatus","accountId":null}"#,
                projections.clone(),
            )
            .unwrap();
        {
            let projections = projections.0.lock().unwrap();
            let Some(RuntimeProjection::RuntimeStatus(status)) = projections.last() else {
                panic!("Native composition must publish the Core Account catalog");
            };
            assert!(status.accounts.is_empty());
            assert!(!status.closed);
        }
        drop(second);
        native.shutdown().await.unwrap();
        native.shutdown().await.unwrap();
        let error = connection(&native)
            .observe(
                "after-shutdown".into(),
                r#"{"type":"runtimeStatus","accountId":null}"#,
                Arc::new(Projections::default()),
            )
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::RuntimeClosed);
        drop(native);

        let reopened = open(&path, key(&path), config()).await.unwrap();
        let projections = Arc::new(Projections::default());
        connection(&reopened)
            .observe(
                "reopened".into(),
                r#"{"type":"runtimeStatus","accountId":null}"#,
                projections.clone(),
            )
            .unwrap();
        {
            let projections = projections.0.lock().unwrap();
            let Some(RuntimeProjection::RuntimeStatus(status)) = projections.last() else {
                panic!("Reopened native composition must publish its catalog");
            };
            assert!(status.accounts.is_empty());
            assert!(!status.closed);
        }
        reopened.shutdown().await.unwrap();
    }
}
