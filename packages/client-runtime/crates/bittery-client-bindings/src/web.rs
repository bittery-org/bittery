use crate::{
    files::{request_file, JsFileSource, JsFileTarget, JsObjectStorage, ObjectStorage},
    observation_buffer::BufferedSink,
    observation_slots::ObservationSlots,
};
use bittery_client_core as core;
use std::{
    collections::HashMap,
    rc::{Rc, Weak},
    sync::{Arc, Mutex},
};
use tokio::sync::Notify;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use zeroize::Zeroizing;

struct JsSerializedReplicaExecutor {
    invoke: js_sys::Function,
}

struct JsSerializedPlatformStorageExecutor {
    invoke: js_sys::Function,
}

struct JsSerializedHttpExecutor {
    invoke: js_sys::Function,
    cancel: js_sys::Function,
}

#[async_trait::async_trait(?Send)]
impl core::SerializedReplicaExecutor for JsSerializedReplicaExecutor {
    async fn invoke(&self, request_json: String) -> Result<String, core::RuntimeError> {
        invoke_serialized(&self.invoke, &request_json, replica_invoke_error).await
    }
}

#[async_trait::async_trait(?Send)]
impl core::SerializedPlatformStorageExecutor for JsSerializedPlatformStorageExecutor {
    async fn invoke(
        &self,
        request_json: Zeroizing<String>,
    ) -> Result<Zeroizing<String>, core::RuntimeError> {
        // Rust retains zeroizing ownership across the await. Crossing wasm-bindgen necessarily
        // creates JS-engine-managed string copies that Rust cannot inspect or wipe.
        invoke_serialized(&self.invoke, &request_json, platform_storage_invoke_error)
            .await
            .map(Zeroizing::new)
    }
}

#[async_trait::async_trait(?Send)]
impl core::SerializedHttpExecutor for JsSerializedHttpExecutor {
    async fn invoke(
        &self,
        request_json: zeroize::Zeroizing<String>,
    ) -> Result<String, core::RuntimeError> {
        invoke_serialized(&self.invoke, &request_json, http_invoke_error).await
    }

    fn cancel(&self, dispatch_id: &str) {
        // Cancellation is best-effort and must not expose a host exception to Runtime policy.
        let _ = self
            .cancel
            .call1(&JsValue::UNDEFINED, &JsValue::from_str(dispatch_id));
    }
}

#[wasm_bindgen]
extern "C" {
    #[derive(Clone)]
    pub type JsLocalDatabases;
    #[wasm_bindgen(method, catch)]
    async fn open(this: &JsLocalDatabases) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    async fn claim(this: &JsLocalDatabases) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    async fn recreate(this: &JsLocalDatabases) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    async fn turn(this: &JsLocalDatabases, at: String) -> Result<JsValue, JsValue>;
}

/// The function that ends the turn of this tab.
struct JsTurn(js_sys::Function);

impl Drop for JsTurn {
    fn drop(&mut self) {
        let _ = self.0.call0(&JsValue::UNDEFINED);
    }
}

struct LocalDatabases(JsLocalDatabases);

#[async_trait::async_trait(?Send)]
impl core::LocalDatabases for LocalDatabases {
    async fn open(&self) -> Result<(), core::RuntimeError> {
        self.0.open().await.map_err(local_data_unavailable)
    }
    async fn claim(&self) -> Result<(), core::RuntimeError> {
        self.0.claim().await.map_err(local_data_unavailable)
    }
    async fn recreate(&self) -> Result<(), core::RuntimeError> {
        self.0.recreate().await.map_err(local_data_unavailable)
    }
    async fn turn(&self, at: &str) -> Option<core::Turn> {
        // Whoever waits may give up, and the browser grants the lock all the same. A turn that
        // cannot be handed over is dropped, which ends it.
        let (turn, granted) = tokio::sync::oneshot::channel();
        let databases = self.0.clone();
        let at = at.to_owned();
        spawn_local(async move {
            if let Ok(Ok(end)) = databases.turn(at).await.map(JsCast::dyn_into) {
                let _ = turn.send(JsTurn(end));
            }
        });
        Some(Box::new(granted.await.ok()?))
    }
}

fn local_data_unavailable(_: JsValue) -> core::RuntimeError {
    core::RuntimeError {
        team_page_problem: None,
        code: core::RuntimeErrorCode::StorageUnavailable,
        message: "Local data is unavailable".into(),
    }
}

async fn invoke_serialized(
    invoke: &js_sys::Function,
    request_json: &str,
    error: fn(&str, Option<&JsValue>) -> core::RuntimeError,
) -> Result<String, core::RuntimeError> {
    let promise = invoke
        .call1(&JsValue::UNDEFINED, &JsValue::from_str(request_json))
        .map_err(|cause| error("invocation failed", Some(&cause)))?
        .dyn_into::<js_sys::Promise>()
        .map_err(|_| error("did not return a Promise", None))?;
    let response = JsFuture::from(promise)
        .await
        .map_err(|cause| error("invocation failed", Some(&cause)))?;
    response
        .as_string()
        .ok_or_else(|| error("returned a non-string response", None))
}

fn replica_invoke_error(reason: &str, cause: Option<&JsValue>) -> core::RuntimeError {
    if cause
        .and_then(|value| js_sys::Reflect::get(value, &JsValue::from_str("code")).ok())
        .and_then(|value| value.as_string())
        .as_deref()
        == Some("STORAGE_UNAVAILABLE")
    {
        return core::RuntimeError {
            team_page_problem: None,
            code: core::RuntimeErrorCode::StorageUnavailable,
            message: "Replica storage is unavailable; close other Bittery tabs and retry".into(),
        };
    }
    core::RuntimeError {
        team_page_problem: None,
        code: core::RuntimeErrorCode::InvariantViolation,
        message: format!("Replica persistence {reason}"),
    }
}

fn lifecycle_js_error(error: core::RuntimeError) -> JsValue {
    if error.code == core::RuntimeErrorCode::StorageUnavailable {
        let value = js_sys::Error::new(&error.message);
        let _ = js_sys::Reflect::set(
            &value,
            &JsValue::from_str("code"),
            &JsValue::from_str("STORAGE_UNAVAILABLE"),
        );
        value.into()
    } else {
        JsValue::from_str(&error.to_string())
    }
}

fn platform_storage_invoke_error(_reason: &str, _cause: Option<&JsValue>) -> core::RuntimeError {
    core::RuntimeError {
        team_page_problem: None,
        code: core::RuntimeErrorCode::InvariantViolation,
        message: "Platform storage invocation failed".into(),
    }
}

fn http_invoke_error(_reason: &str, _cause: Option<&JsValue>) -> core::RuntimeError {
    core::RuntimeError {
        team_page_problem: None,
        code: core::RuntimeErrorCode::InvariantViolation,
        message: "HTTP transport invocation failed".into(),
    }
}

/// Opens what a share link carries, or answers with nothing. The page of a link calls this without a
/// Runtime, because whoever opens one has no Account.
#[wasm_bindgen(js_name = openSharedItem)]
pub fn open_shared_item(
    share_key: String,
    encrypted_item_data: String,
    encryption_iv: String,
) -> Option<String> {
    let share_key = Zeroizing::new(share_key);
    core::open_shared_item(&share_key, encrypted_item_data, encryption_iv)
        .map(|mut item| std::mem::take(&mut *item))
}

#[wasm_bindgen]
pub struct WebClientRuntime {
    inner: Arc<core::Runtime>,
    cancellations: Mutex<HashMap<String, core::RequestCancellation>>,
    // The drain task holds a weak reference to this table and nothing else, so it can never keep
    // a freed Runtime alive: it stops the first time it wakes and finds the table gone.
    observations: Rc<ObservationSlots<WebObservation>>,
    wake: Arc<Notify>,
}

struct WebObservation {
    handle: Arc<core::ObservationHandle>,
    sink: Arc<BufferedSink>,
    callback: js_sys::Function,
}

impl WebObservation {
    fn close(&self) {
        if !self.sink.is_closed() {
            self.sink.close();
            self.handle.close();
        }
    }

    fn deliver(&self) -> Result<(), JsValue> {
        self.sink.drain(|projection| {
            let json = Zeroizing::new(
                serde_json::to_string(&projection)
                    .map_err(|error| JsValue::from_str(&error.to_string()))?,
            );
            self.callback
                .call1(&JsValue::UNDEFINED, &JsValue::from_str(&json))
                .map(|_| ())
        })
    }
}

/// Delivers what the Runtime publishes when no host call is in flight.
///
/// The wasm-bindgen executor polls this task from a microtask, where the Runtime holds nothing.
/// Publishing only wakes the task; it never calls the host itself.
async fn drain_published_observations(
    observations: Weak<ObservationSlots<WebObservation>>,
    wake: Arc<Notify>,
) {
    loop {
        wake.notified().await;
        let Some(observations) = observations.upgrade() else {
            return;
        };
        for id in observations.ids() {
            let Some(observation) = observations.get(&id) else {
                continue;
            };
            // Nobody is waiting on this drain, so a host callback that throws can only be
            // reported to the host that threw. The projection it refused is dropped; the next
            // publication wakes this task again.
            let _ = observation.deliver();
        }
    }
}

#[wasm_bindgen]
impl WebClientRuntime {
    #[wasm_bindgen(js_name = installLocalDatabases)]
    pub fn install_local_databases(&self, databases: JsLocalDatabases) {
        self.inner
            .install_local_databases(Arc::new(LocalDatabases(databases)));
    }

    #[doc(hidden)]
    #[wasm_bindgen(js_name = withConfiguredHost)]
    #[allow(
        clippy::too_many_arguments,
        reason = "the fixed browser composition receives each closed primitive executor explicitly"
    )]
    pub fn with_configured_host(
        replica_invoke: js_sys::Function,
        platform_storage_invoke: js_sys::Function,
        http_invoke: js_sys::Function,
        http_cancel: js_sys::Function,
        object_storage: JsObjectStorage,
        client_id: String,
        platform: String,
        version: String,
        client_tab: Option<String>,
    ) -> Result<Self, JsValue> {
        let platform = client_platform(&platform)?;
        let config = core::AuthClientConfig::new(client_id, platform, version)
            .and_then(|config| match client_tab {
                Some(tab) => config.with_tab(tab),
                None => Ok(config),
            })
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let inner = core::Runtime::with_configured_serialized_executors(
            Arc::new(JsSerializedReplicaExecutor {
                invoke: replica_invoke,
            }),
            Arc::new(JsSerializedPlatformStorageExecutor {
                invoke: platform_storage_invoke,
            }),
            Arc::new(JsSerializedHttpExecutor {
                invoke: http_invoke,
                cancel: http_cancel,
            }),
            config,
        );
        inner.install_object_storage(Arc::new(ObjectStorage(object_storage)));
        Ok(Self::from_inner(inner))
    }

    fn from_inner(inner: Arc<core::Runtime>) -> Self {
        let observations = Rc::new(ObservationSlots::new());
        let wake = Arc::new(Notify::new());
        spawn_local(drain_published_observations(
            Rc::downgrade(&observations),
            Arc::clone(&wake),
        ));
        // The Runtime owns every accepted Operation until an authoritative outcome, and it has no
        // scheduler of its own. This is the Worker's executor lending it one: the loop is not tied
        // to any host call, so an Operation accepted offline keeps being retried while the page
        // does nothing at all. It returns when the Runtime closes.
        spawn_local(Arc::clone(&inner).run_background_work());
        Self {
            inner,
            cancellations: Mutex::new(HashMap::new()),
            observations,
            wake,
        }
    }

    pub async fn open(&self) -> Result<(), JsValue> {
        self.inner.open().await.map_err(lifecycle_js_error)
    }

    #[cfg(feature = "binding-test-harness")]
    #[doc(hidden)]
    #[wasm_bindgen(js_name = sleepDeviceTimerForTest)]
    pub async fn sleep_device_timer_for_test(
        milliseconds: String,
        cancellation: js_sys::Promise,
    ) -> Result<bool, JsValue> {
        let delay = milliseconds
            .parse::<u64>()
            .map_err(|_| JsValue::from_str("Invalid timer delay"))?;
        if delay.to_string() != milliseconds {
            return Err(JsValue::from_str("Invalid timer delay"));
        }
        tokio::select! {
            () = core::sleep_device_timer_for_test(delay) => Ok(true),
            _ = wasm_bindgen_futures::JsFuture::from(cancellation) => Ok(false),
        }
    }

    #[cfg(feature = "binding-test-harness")]
    #[doc(hidden)]
    #[wasm_bindgen(js_name = seedCreateVaultTestAuthority)]
    pub async fn seed_create_vault_test_authority(
        &self,
        server_url: String,
        second_account: Option<bool>,
    ) -> Result<(), JsValue> {
        self.inner
            .seed_create_vault_binding_test_authority(server_url, second_account.unwrap_or(false))
            .await
            .map_err(|error| JsValue::from_str(&error.to_string()))
    }

    /// `source` is the file that comes along, and without one the answer may put a file into `target`.
    pub async fn request_json(
        &self,
        request_id: String,
        request_json: String,
        source: Option<JsFileSource>,
        target: JsFileTarget,
    ) -> Result<String, JsValue> {
        let request_json = Zeroizing::new(request_json);
        let request: core::RuntimeRequest = serde_json::from_str(&request_json)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let cancellation = core::RequestCancellation::new();
        self.cancellations
            .lock()
            .expect("cancellation lock poisoned")
            .insert(request_id.clone(), cancellation.clone());
        let file = request_file(source, target);
        let answer = self
            .inner
            .answer(request, Some(file), cancellation, |outcome| {
                // The declared outcome envelope, not Serde's implicit `Result` spelling, is the contract.
                serde_json::to_string(&core::RuntimeOutcome::from(outcome))
            });
        let answer = answer.await;
        self.cancellations
            .lock()
            .expect("cancellation lock poisoned")
            .remove(&request_id);
        self.flush_observations()?;
        answer.map_err(|_| JsValue::from_str("Runtime outcome encoding failed"))
    }

    #[allow(
        clippy::arc_with_non_send_sync,
        reason = "WASM is single-threaded, and the Worker keeps an observation until it is closed"
    )]
    pub fn observe_json(
        &self,
        observation_id: String,
        request_json: String,
        callback: js_sys::Function,
    ) -> Result<(), JsValue> {
        let request: core::ObservationRequest = serde_json::from_str(&request_json)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let sink = Arc::new(BufferedSink::new(Arc::clone(&self.wake)));
        let handle = self
            .inner
            .observe(request, sink.clone())
            .map_err(lifecycle_js_error)?;
        let observation = Arc::new(WebObservation {
            handle,
            sink,
            callback,
        });
        // A repeated id is a host defect. Closing the previous handle instead would strand
        // its consumer and hand its `unobserve` to whoever claimed the id last.
        self.observations
            .insert_new(observation_id.clone(), Arc::clone(&observation))
            .map_err(|error| {
                observation.close();
                JsValue::from_str(&error.to_string())
            })?;
        self.flush_observation(&observation_id)
    }

    pub fn unobserve(&self, observation_id: &str) {
        if let Some(observation) = self.observations.remove(observation_id) {
            observation.close();
        }
    }

    pub fn cancel(&self, request_id: &str) {
        if let Some(cancellation) = self
            .cancellations
            .lock()
            .expect("cancellation lock poisoned")
            .get(request_id)
        {
            cancellation.cancel();
        }
    }

    pub async fn close(&self) {
        let cancellations: Vec<_> = self
            .cancellations
            .lock()
            .expect("cancellation lock poisoned")
            .drain()
            .map(|(_, cancellation)| cancellation)
            .collect();
        for cancellation in cancellations {
            cancellation.cancel();
        }
        self.inner.close().await;
        for observation in self.observations.drain() {
            observation.close();
        }
    }
}

// Freeing the Runtime from JavaScript leaves the drain task parked on a wake that nothing will
// send. One last wake lets it observe the dropped table and finish.
impl Drop for WebClientRuntime {
    fn drop(&mut self) {
        self.wake.notify_one();
    }
}

fn client_platform(platform: &str) -> Result<core::ClientPlatform, JsValue> {
    match platform {
        "web" => Ok(core::ClientPlatform::Web),
        "desktop" => Ok(core::ClientPlatform::Desktop),
        "mobile" => Ok(core::ClientPlatform::Mobile),
        "extension" => Ok(core::ClientPlatform::Extension),
        _ => Err(JsValue::from_str(
            "authentication client platform is invalid",
        )),
    }
}

impl WebClientRuntime {
    fn flush_observations(&self) -> Result<(), JsValue> {
        for id in self.observations.ids() {
            self.flush_observation(&id)?;
        }
        Ok(())
    }

    fn flush_observation(&self, observation_id: &str) -> Result<(), JsValue> {
        match self.observations.get(observation_id) {
            Some(observation) => observation.deliver(),
            None => Ok(()),
        }
    }
}
