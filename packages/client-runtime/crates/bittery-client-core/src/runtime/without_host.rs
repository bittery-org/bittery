//! A Runtime without the parts of a host. Only tests start one, also those of the desktop app.
use super::*;
use crate::replica::InMemoryReplica;

#[cfg_attr(
    target_arch = "wasm32",
    allow(
        clippy::arc_with_non_send_sync,
        reason = "WASM is single-threaded, while Arc keeps the Runtime lifetime identical across bindings"
    )
)]
impl Runtime {
    pub fn new() -> Arc<Self> {
        Self::offline(Arc::new(InMemoryReplica::default()))
    }

    #[cfg(test)]
    pub(crate) fn with_serialized_replica_executor(
        executor: Arc<dyn SerializedReplicaExecutor>,
    ) -> Arc<Self> {
        Self::offline(Arc::new(SerializedReplicaPersistence::new(executor)))
    }

    pub fn with_serialized_executors(
        replica: Arc<dyn SerializedReplicaExecutor>,
        platform: Arc<dyn SerializedPlatformStorageExecutor>,
        http: Arc<dyn SerializedHttpExecutor>,
    ) -> Arc<Self> {
        Self::with_executors(replica, platform, http, None)
    }

    fn offline(persistence: Arc<dyn ReplicaPersistence>) -> Arc<Self> {
        Self::with_persistence(
            persistence,
            Arc::new(PlatformStorage::unavailable()),
            Arc::new(HttpTransport::unavailable()),
            None,
            true,
            Arc::new(SystemClock),
            Arc::new(SystemDeviceTimer),
        )
    }
}
