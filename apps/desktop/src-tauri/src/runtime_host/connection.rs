use bittery_client_core::{
    ObservationHandle, ObservationSink, RequestCancellation, Runtime, RuntimeError,
    RuntimeErrorCode, RuntimeOutcome, RuntimeProjection, RuntimeRequest,
};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};

/// One renderer attachment to a process-owned Runtime. Detachment never closes the owner.
pub(super) struct RuntimeConnection {
    runtime: Arc<Runtime>,
    startup_error: Option<RuntimeError>,
    state: Arc<Mutex<ConnectionState>>,
}

#[derive(Default)]
struct ConnectionState {
    closed: bool,
    observations: HashMap<String, Arc<Registration>>,
    requests: HashMap<String, RequestCancellation>,
}

struct Registration {
    active: AtomicBool,
    handle: Mutex<Option<Arc<ObservationHandle>>>,
    sink: Arc<dyn ObservationSink>,
}

impl Registration {
    fn retire(&self) {
        self.active.store(false, Ordering::SeqCst);
        let handle = self
            .handle
            .lock()
            .expect("Observation registration poisoned")
            .take();
        if let Some(handle) = handle {
            handle.close();
        }
    }
}

impl ObservationSink for Registration {
    fn publish(&self, projection: RuntimeProjection) {
        // Core owns Account/lock publication fencing. This token only prevents new delivery to a
        // detached caller. The renderer also rejects its already in-flight connection messages.
        if self.active.load(Ordering::SeqCst) {
            self.sink.publish(projection);
        }
    }

    fn retract(&self) {
        self.sink.retract();
    }
}

fn failure(code: RuntimeErrorCode, message: &str) -> RuntimeError {
    RuntimeError {
        code,
        message: message.into(),
        team_page_problem: None,
    }
}

impl RuntimeConnection {
    pub(super) fn new(runtime: Arc<Runtime>) -> Self {
        Self::with_startup_error(runtime, None)
    }

    pub(super) fn with_startup_error(
        runtime: Arc<Runtime>,
        startup_error: Option<RuntimeError>,
    ) -> Self {
        Self {
            runtime,
            startup_error,
            state: Arc::new(Mutex::new(ConnectionState::default())),
        }
    }

    /// Admits the request at once, so a Cancel that follows cannot miss it. The caller runs what this
    /// returns to its end: whoever stops waiting must not stop a change halfway.
    ///
    /// `deliver` gets the answer as JSON in the same step in which Core looks at the Session, so it
    /// neither waits nor calls the Runtime. A caller that cancelled or left gets nothing.
    pub(super) fn request(
        &self,
        id: String,
        request_json: &str,
        deliver: impl FnOnce(String) + Send + 'static,
    ) -> Result<impl std::future::Future<Output = ()> + Send + 'static, RuntimeError> {
        let request: RuntimeRequest = serde_json::from_str(request_json).map_err(|_| {
            failure(
                RuntimeErrorCode::InvariantViolation,
                "Invalid Runtime request",
            )
        })?;
        if let Some(error) = &self.startup_error {
            if !matches!(
                request,
                RuntimeRequest::Wipe
                    | RuntimeRequest::InspectLocalData
                    | RuntimeRequest::ResetLocalData
            ) {
                return Err(error.clone());
            }
        }
        let cancellation = RequestCancellation::new();
        {
            let mut state = self
                .state
                .lock()
                .expect("Runtime connection state poisoned");
            if state.closed {
                return Err(failure(
                    RuntimeErrorCode::RuntimeClosed,
                    "Renderer connection is closed",
                ));
            }
            if id.is_empty() || state.requests.contains_key(&id) {
                return Err(failure(
                    RuntimeErrorCode::InvariantViolation,
                    "Request ID is empty or already registered",
                ));
            }
            state.requests.insert(id.clone(), cancellation.clone());
        }
        let runtime = self.runtime.clone();
        let state = self.state.clone();
        Ok(async move {
            let answered = runtime.answer(request, None, cancellation, |outcome| {
                let mut state = state.lock().expect("Runtime connection state poisoned");
                if state.requests.remove(&id).is_none() {
                    return;
                }
                if let Ok(answer) = serde_json::to_string(&RuntimeOutcome::from(outcome)) {
                    deliver(answer);
                }
            });
            answered.await;
        })
    }

    pub(super) fn cancel(&self, id: &str) {
        if let Some(cancellation) = self
            .state
            .lock()
            .expect("Runtime connection state poisoned")
            .requests
            .remove(id)
        {
            cancellation.cancel();
        }
    }

    pub(super) fn observe(
        &self,
        id: String,
        request_json: &str,
        sink: Arc<dyn ObservationSink>,
    ) -> Result<(), RuntimeError> {
        if let Some(error) = &self.startup_error {
            return Err(error.clone());
        }
        let request = serde_json::from_str(request_json).map_err(|_| {
            failure(
                RuntimeErrorCode::InvariantViolation,
                "Invalid Runtime observation",
            )
        })?;
        let registration = Arc::new(Registration {
            active: AtomicBool::new(true),
            handle: Mutex::new(None),
            sink,
        });
        {
            let mut state = self
                .state
                .lock()
                .expect("Runtime connection state poisoned");
            if state.closed {
                return Err(failure(
                    RuntimeErrorCode::RuntimeClosed,
                    "Renderer connection is closed",
                ));
            }
            if id.is_empty() || state.observations.contains_key(&id) {
                return Err(failure(
                    RuntimeErrorCode::InvariantViolation,
                    "Observation ID is empty or already registered",
                ));
            }
            state.observations.insert(id.clone(), registration.clone());
        }
        let result = self.runtime.observe(request, registration.clone());
        let mut state = self
            .state
            .lock()
            .expect("Runtime connection state poisoned");
        let still_registered = state
            .observations
            .get(&id)
            .is_some_and(|current| Arc::ptr_eq(current, &registration));
        match result {
            Ok(handle) if still_registered => {
                *registration
                    .handle
                    .lock()
                    .expect("Observation registration poisoned") = Some(handle);
                Ok(())
            }
            Ok(handle) => {
                drop(state);
                handle.close();
                Err(failure(
                    RuntimeErrorCode::Cancelled,
                    "Observation detached during registration",
                ))
            }
            Err(error) => {
                if still_registered {
                    state.observations.remove(&id);
                }
                registration.active.store(false, Ordering::SeqCst);
                Err(error)
            }
        }
    }

    pub(super) fn unobserve(&self, id: &str) {
        let registration = {
            let mut state = self
                .state
                .lock()
                .expect("Runtime connection state poisoned");
            let registration = state.observations.remove(id);
            if let Some(registration) = &registration {
                registration.active.store(false, Ordering::SeqCst);
            }
            registration
        };
        if let Some(registration) = registration {
            registration.retire();
        }
    }

    pub(super) fn close(&self) {
        let (observations, requests) = {
            let mut state = self
                .state
                .lock()
                .expect("Runtime connection state poisoned");
            state.closed = true;
            // Retire before releasing the registry, including registrations awaiting Core's
            // synchronous initial callback. Handles are closed outside this lock for reentrancy.
            for registration in state.observations.values() {
                registration.active.store(false, Ordering::SeqCst);
            }
            (
                std::mem::take(&mut state.observations),
                std::mem::take(&mut state.requests),
            )
        };
        for cancellation in requests.into_values() {
            cancellation.cancel();
        }
        for registration in observations.into_values() {
            registration.retire();
        }
    }
}

impl Drop for RuntimeConnection {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bittery_client_core::{RuntimeErrorCode, RuntimeProjection};
    use std::sync::Mutex;

    #[derive(Default)]
    struct Projections(Mutex<Vec<RuntimeProjection>>);

    impl ObservationSink for Projections {
        fn publish(&self, projection: RuntimeProjection) {
            self.0.lock().unwrap().push(projection);
        }

        fn retract(&self) {}
    }

    const STATUS: &str = r#"{"type":"runtimeStatus","accountId":null}"#;

    /// Sends the request to its end. Nothing means that nobody heard the answer.
    async fn answer(
        connection: &RuntimeConnection,
        id: &str,
        request: &str,
    ) -> Result<Option<RuntimeOutcome>, RuntimeError> {
        let (heard, answer) = tokio::sync::oneshot::channel();
        let deliver = move |answer| drop(heard.send(answer));
        connection.request(id.into(), request, deliver)?.await;
        let answer = answer.await.ok();
        Ok(answer.map(|answer| serde_json::from_str(&answer).unwrap()))
    }

    const LOCK: &str = r#"{"type":"lock","accountId":"missing"}"#;

    #[tokio::test]
    async fn a_request_that_was_cancelled_before_it_ran_answers_nobody() {
        let runtime = Runtime::new();
        runtime.open().await.unwrap();
        let connection = RuntimeConnection::new(runtime.clone());
        let refuse = |_: String| panic!("nobody waits for this answer");
        let pending = connection.request("request".into(), LOCK, refuse).unwrap();
        assert!(connection.request("request".into(), LOCK, refuse).is_err());
        connection.cancel("request");
        pending.await;
        let again = answer(&connection, "request", LOCK).await.unwrap();
        assert!(again.is_some());
        runtime.close().await;
    }

    #[tokio::test]
    async fn detached_renderer_cannot_observe_but_another_renderer_keeps_the_same_owner() {
        let runtime = Runtime::new();
        runtime.open().await.unwrap();
        let first = RuntimeConnection::new(runtime.clone());
        first
            .observe("status".into(), STATUS, Arc::new(Projections::default()))
            .unwrap();
        first.close();
        let error = first
            .observe("later".into(), STATUS, Arc::new(Projections::default()))
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::RuntimeClosed);

        let second = RuntimeConnection::new(runtime.clone());
        let projections = Arc::new(Projections::default());
        second
            .observe("status".into(), STATUS, projections.clone())
            .unwrap();
        assert_eq!(projections.0.lock().unwrap().len(), 1);
        runtime.close().await;
    }

    #[tokio::test]
    async fn duplicate_observation_cannot_replace_a_live_registration() {
        let runtime = Runtime::new();
        runtime.open().await.unwrap();
        let connection = RuntimeConnection::new(runtime.clone());
        connection
            .observe("status".into(), STATUS, Arc::new(Projections::default()))
            .unwrap();
        let error = connection
            .observe("status".into(), STATUS, Arc::new(Projections::default()))
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::InvariantViolation);
        connection.unobserve("status");
        connection
            .observe("status".into(), STATUS, Arc::new(Projections::default()))
            .unwrap();
        runtime.close().await;
    }

    #[tokio::test]
    async fn renderer_request_uses_the_generated_core_outcome_and_rejects_after_detach() {
        let runtime = Runtime::new();
        runtime.open().await.unwrap();
        let connection = RuntimeConnection::new(runtime.clone());
        let outcome = answer(&connection, "request-1", LOCK).await.unwrap();
        assert!(
            matches!(outcome, Some(RuntimeOutcome::Succeeded(bittery_client_core::RuntimeResponse::AccessChanged { account_id, access: bittery_client_core::AccountAccessState::SignedOut })) if account_id.as_str() == "missing")
        );
        connection.close();
        let error = answer(&connection, "request-2", LOCK).await.err().unwrap();
        assert_eq!(error.code, RuntimeErrorCode::RuntimeClosed);
        runtime.close().await;
    }

    #[tokio::test]
    async fn detachment_during_initial_projection_does_not_leave_a_live_registration() {
        struct CloseOnPublish(std::sync::Weak<RuntimeConnection>);
        impl ObservationSink for CloseOnPublish {
            fn publish(&self, _projection: RuntimeProjection) {
                self.0.upgrade().unwrap().close();
            }

            fn retract(&self) {}
        }
        let runtime = Runtime::new();
        runtime.open().await.unwrap();
        let connection = Arc::new(RuntimeConnection::new(runtime.clone()));
        let error = connection
            .observe(
                "status".into(),
                STATUS,
                Arc::new(CloseOnPublish(Arc::downgrade(&connection))),
            )
            .unwrap_err();
        assert_eq!(error.code, RuntimeErrorCode::Cancelled);
        // Observation close and Runtime close both wait for deliveries. Reentrant detachment
        // must leave neither a live handle nor a delivery deadlock behind.
        tokio::time::timeout(std::time::Duration::from_secs(1), runtime.close())
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn malformed_renderer_protocol_is_rejected_without_poisoning_the_connection() {
        let runtime = Runtime::new();
        runtime.open().await.unwrap();
        let connection = RuntimeConnection::new(runtime.clone());
        assert_eq!(
            answer(&connection, "bad", "{").await.err().unwrap().code,
            RuntimeErrorCode::InvariantViolation
        );
        assert_eq!(
            connection
                .observe("bad".into(), "{", Arc::new(Projections::default()))
                .unwrap_err()
                .code,
            RuntimeErrorCode::InvariantViolation
        );
        connection
            .observe("status".into(), STATUS, Arc::new(Projections::default()))
            .unwrap();
        runtime.close().await;
    }

    #[tokio::test]
    async fn a_caller_that_leaves_does_not_stop_a_wipe() {
        use async_trait::async_trait;
        use bittery_client_core::{
            PlatformStorageArea, PlatformStorageRequest, PlatformStorageResponse,
            SerializedPlatformStorageExecutor, SqliteReplica,
        };
        use tokio::sync::{Notify, Semaphore};
        use zeroize::Zeroizing;

        struct CleanupGate {
            entered: Notify,
            /// Closed until the test opens it for good.
            gate: Semaphore,
            completed: Notify,
        }

        #[async_trait]
        impl SerializedPlatformStorageExecutor for CleanupGate {
            async fn invoke(
                &self,
                request: Zeroizing<String>,
            ) -> Result<Zeroizing<String>, RuntimeError> {
                let request: PlatformStorageRequest = serde_json::from_str(&request).unwrap();
                let response = match &request {
                    PlatformStorageRequest::Get { .. } => {
                        PlatformStorageResponse::Value { value: None }
                    }
                    PlatformStorageRequest::DeletePrefix { area, .. } => {
                        if *area == PlatformStorageArea::DeviceSecret {
                            self.entered.notify_one();
                            let _open = self.gate.acquire().await.unwrap();
                        }
                        if *area == PlatformStorageArea::SessionSecret {
                            self.completed.notify_one();
                        }
                        PlatformStorageResponse::Done
                    }
                    _ => PlatformStorageResponse::Done,
                };
                Ok(Zeroizing::new(serde_json::to_string(&response).unwrap()))
            }
        }

        for mode in ["cancel", "close"] {
            let directory = tempfile::tempdir().unwrap();
            let gate = Arc::new(CleanupGate {
                entered: Notify::new(),
                gate: Semaphore::new(0),
                completed: Notify::new(),
            });
            let runtime = Runtime::with_serialized_executors(
                Arc::new(SqliteReplica::open(directory.path().join("replica.sqlite")).unwrap()),
                gate.clone(),
                Arc::new(super::super::http::NativeHttpExecutor::new().unwrap()),
            );
            runtime.open().await.unwrap();
            let connection = RuntimeConnection::new(runtime.clone());
            let refuse = |_: String| panic!("nobody waits for this answer");
            let wipe = connection.request("cleanup".into(), r#"{"type":"wipe"}"#, refuse);
            let wiping = tokio::spawn(wipe.unwrap());
            gate.entered.notified().await;
            match mode {
                "cancel" => connection.cancel("cleanup"),
                "close" => connection.close(),
                _ => unreachable!(),
            }
            gate.gate.add_permits(1);
            wiping.await.unwrap();
            tokio::time::timeout(std::time::Duration::from_secs(1), gate.completed.notified())
                .await
                .expect("Core cleanup must continue after its caller stops waiting");
            tokio::time::timeout(std::time::Duration::from_secs(1), runtime.close())
                .await
                .unwrap();
        }
    }
}
