//! The Runtime for an app in Kotlin or Swift. Requests, answers and projections cross as the JSON of the
//! Runtime protocol, so no type is written a second time. The app supplies a folder and `DeviceKeys`.

#[cfg(target_os = "android")]
mod android;
mod files;
mod keys;
mod picture;

use crate::{device_id, works_without_storage, NativeRuntime, SealedSecrets};
use bittery_client_core::{
    secret_json, AuthClientConfig, ClientPlatform, ObservationHandle, ObservationSink,
    RequestCancellation, RuntimeError, RuntimeErrorCode, RuntimeOutcome, RuntimeProjection,
    RuntimeRequest,
};
use keys::BoundBiometrics;
pub use keys::{BiometricStatus, DeviceKeys, KeyError};
use picture::Pictures;
use std::{
    os::fd::{FromRawFd, OwnedFd},
    path::PathBuf,
    sync::Arc,
};
use tokio::{sync::oneshot, task::JoinHandle};
use zeroize::Zeroizing;

/// Two threads are enough: one may talk to the app while the other goes on. What blocks has its own.
const WORKERS: usize = 2;

#[derive(uniffi::Record)]
pub struct CoreConfig {
    /// Belongs to the Runtime alone, and no backup may contain it.
    pub data_dir: String,
    pub app_version: String,
    /// Like "Android 16". Without it the devices of an Account show a phone without a name.
    #[uniffi(default = None)]
    pub system: Option<String>,
    /// For a process beside the app that opens an Account for one answer, like the AutoFill extension of iOS.
    #[uniffi(default = false)]
    pub only_answers: bool,
}

/// Why something could not even begin. The code is one of the protocol's `RuntimeErrorCode`.
#[derive(Debug, uniffi::Error)]
pub enum CoreError {
    Refused { code: String },
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self::Refused { code } = self;
        formatter.write_str(code)
    }
}

impl std::error::Error for CoreError {}

impl From<RuntimeError> for CoreError {
    fn from(error: RuntimeError) -> Self {
        // The message is for developers and never for a person, so it stays here.
        let code = serde_json::to_value(error.code).ok();
        let code = code.as_ref().and_then(|code| code.as_str());
        Self::Refused {
            code: code.unwrap_or("INVARIANT_VIOLATION").to_owned(),
        }
    }
}

impl From<uniffi::UnexpectedUniFFICallbackError> for CoreError {
    fn from(_: uniffi::UnexpectedUniFFICallbackError) -> Self {
        failure(RuntimeErrorCode::InvariantViolation).into()
    }
}

fn failure(code: RuntimeErrorCode) -> RuntimeError {
    RuntimeError {
        code,
        message: "The native app could not be served".into(),
        team_page_problem: None,
    }
}

/// Gets every state of one observation, on a thread of the Runtime that holds a lock. So it only hands
/// the text on, returns at once and never calls `BitteryCore`.
#[uniffi::export(with_foreign)]
pub trait ProjectionSink: Send + Sync {
    fn publish(&self, projection_json: String) -> Result<(), CoreError>;
    /// Whatever was published here and not shown yet is void, for example because the Account locked.
    fn retract(&self) -> Result<(), CoreError>;
}

struct Sink(Arc<dyn ProjectionSink>);

impl ObservationSink for Sink {
    fn publish(&self, projection: RuntimeProjection) {
        if let Ok(projection) = serde_json::to_string(&projection) {
            // A sink that fails is broken, and nothing else may stop because of it.
            let _ = self.0.publish(projection);
        }
    }

    fn retract(&self) {
        let _ = self.0.retract();
    }
}

/// Freeing it ends the observation.
#[derive(uniffi::Object)]
pub struct Observation {
    _handle: Arc<ObservationHandle>,
}

/// The one Runtime of this process.
#[derive(uniffi::Object)]
pub struct BitteryCore {
    /// Both are there until the end.
    parts: Option<(Arc<NativeRuntime>, tokio::runtime::Runtime)>,
    pictures: Arc<Pictures>,
}

#[uniffi::export]
impl BitteryCore {
    /// Databases that cannot be read are no failure here. `observe` then answers `STORAGE_UNAVAILABLE`,
    /// and `request` only resets them. After a reset the app opens a new one.
    #[uniffi::constructor]
    pub async fn open(
        config: CoreConfig,
        keys: Arc<dyn DeviceKeys>,
    ) -> Result<Arc<Self>, CoreError> {
        let workers = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(WORKERS)
            .thread_name("bittery-core")
            .enable_all()
            .build()
            .map_err(|_| failure(RuntimeErrorCode::InvariantViolation))?;
        let pictures = Arc::new(Pictures::new()?);
        let opening = workers.spawn(open_native(config, keys, pictures.0.clone()));
        let native = opening
            .await
            .map_err(|_| failure(RuntimeErrorCode::InvariantViolation))?;
        // A Runtime of Tokio must not end inside of a future.
        let native = match native {
            Ok(native) => native,
            Err(error) => {
                workers.shutdown_background();
                return Err(error.into());
            }
        };
        Ok(Arc::new(Self {
            parts: Some((Arc::new(native), workers)),
            pictures,
        }))
    }

    /// Always answers with a `RuntimeOutcome`, also when something failed. Dropping the call tells the Runtime
    /// that nobody waits any more, and a change that has begun still comes to its end.
    ///
    /// It never answers with `Err`. Only with a `Result` does Swift get a call that can throw, and then it is
    /// the app that decides what happens if Rust stops in the middle of it.
    pub async fn request(&self, request_json: String) -> Result<String, CoreError> {
        Ok(self.answer_to(request_json, None).await)
    }

    /// `uploadAttachment` reads `file`, and `downloadAttachment` writes it. The app gives the descriptor
    /// away: Rust closes it, whatever becomes of the request. After a download that failed, what was
    /// written is gone, and the app deletes the empty file.
    ///
    /// # Panics
    ///
    /// When `file` is no descriptor.
    pub async fn request_with_file(
        &self,
        request_json: String,
        file: i32,
    ) -> Result<String, CoreError> {
        assert!(file >= 0, "the app gives an open file");
        // SAFETY: The app has opened it and gave it away, so nobody else closes it.
        let file = unsafe { OwnedFd::from_raw_fd(file) };
        Ok(self.answer_to(request_json, Some(file)).await)
    }

    pub fn observe(
        &self,
        observation_json: String,
        sink: Arc<dyn ProjectionSink>,
    ) -> Result<Arc<Observation>, CoreError> {
        let (native, _) = self.parts();
        if let Some(error) = native.startup_error() {
            return Err(error.clone().into());
        }
        let observation = serde_json::from_str(&observation_json)
            .map_err(|_| failure(RuntimeErrorCode::InvariantViolation))?;
        let handle = native.core().observe(observation, Arc::new(Sink(sink)))?;
        Ok(Arc::new(Observation { _handle: handle }))
    }

    /// The sign of a website or the picture of a Vault. `None` when there is none. Core adds what opens
    /// the Server, so the app passes on the address as it is.
    pub async fn picture(&self, url: String) -> Option<Vec<u8>> {
        let (native, workers) = self.parts();
        let pictures = self.pictures.clone();
        let (address, pin) = native.core().server_picture(url)?;
        let url = crate::exact_http_url(&address).ok()?;
        let loading = workers.spawn(async move { pictures.load(url, pin).await });
        loading.await.ok()?
    }

    /// The app sleeps soon. Until `wake`, no file is locked, others may use the databases, and whatever
    /// wants to store something waits. Android needs neither: its databases belong to one process.
    pub async fn sleep(&self) -> Result<(), CoreError> {
        let (native, workers) = self.parts();
        let native = native.clone();
        ended(workers.spawn(async move { native.sleep().await })).await
    }

    /// Comes before anything else once somebody is back. `recheckDevice` then says what may still be
    /// seen. `STORAGE_UNAVAILABLE` means that another process has reset the databases: the app shuts this
    /// one down and opens a new one, as after a reset of its own.
    pub async fn wake(&self) -> Result<(), CoreError> {
        let (native, workers) = self.parts();
        let native = native.clone();
        ended(workers.spawn(async move { native.wake().await })).await
    }

    /// Ends all work and lets others at the databases. Apart from tests, only a reset needs it: a process
    /// that ends loses nothing.
    pub async fn shutdown(&self) -> Result<(), CoreError> {
        let (native, workers) = self.parts();
        let native = native.clone();
        ended(workers.spawn(async move { native.shutdown().await })).await
    }
}

async fn ended(work: JoinHandle<Result<(), RuntimeError>>) -> Result<(), CoreError> {
    let end = work.await;
    Ok(end.map_err(|_| failure(RuntimeErrorCode::InvariantViolation))??)
}

type Begun = (oneshot::Receiver<Zeroizing<String>>, CancelOnDrop);

impl BitteryCore {
    fn parts(&self) -> &(Arc<NativeRuntime>, tokio::runtime::Runtime) {
        self.parts.as_ref().expect("it is there until the end")
    }

    async fn answer_to(&self, request_json: String, file: Option<OwnedFd>) -> String {
        let request_json = Zeroizing::new(request_json);
        let outcome = match self.begin(&request_json, file) {
            Ok((answer, _cancel)) => answer.await.ok(),
            Err(error) => Some(spelled(RuntimeOutcome::Failed(error))),
        };
        let mut outcome = outcome.unwrap_or_else(|| {
            spelled(RuntimeOutcome::Failed(failure(
                RuntimeErrorCode::RuntimeClosed,
            )))
        });
        std::mem::take(&mut *outcome)
    }

    fn begin(&self, request_json: &str, file: Option<OwnedFd>) -> Result<Begun, RuntimeError> {
        let request: RuntimeRequest = serde_json::from_str(request_json)
            .map_err(|_| failure(RuntimeErrorCode::InvariantViolation))?;
        let file = file.and_then(|file| files::file_of(&request, file));
        let (native, workers) = self.parts();
        if let Some(error) = native.startup_error() {
            if !works_without_storage(&request) {
                return Err(error.clone());
            }
        }
        let cancellation = RequestCancellation::new();
        let cancel = CancelOnDrop(cancellation.clone());
        let core = native.core().clone();
        let (heard, answer) = oneshot::channel();
        workers.spawn(async move {
            let deliver = |outcome: Result<_, _>| {
                // Nobody waits any more, so nobody gets it.
                let _ = heard.send(spelled(RuntimeOutcome::from(outcome)));
            };
            core.answer(request, file, cancellation, deliver).await;
        });
        Ok((answer, cancel))
    }
}

impl Drop for BitteryCore {
    fn drop(&mut self) {
        let Some((native, workers)) = self.parts.take() else {
            return;
        };
        // The app may free it on a thread that must not wait.
        std::thread::spawn(move || {
            let _ = workers.block_on(native.shutdown());
            drop(native);
            workers.shutdown_background();
        });
    }
}

struct CancelOnDrop(RequestCancellation);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

fn spelled(outcome: RuntimeOutcome) -> Zeroizing<String> {
    let text = secret_json(&outcome);
    Zeroizing::new(text.unwrap_or_else(|_| {
        r#"{"type":"failed","value":{"code":"INVARIANT_VIOLATION","message":""}}"#.into()
    }))
}

async fn open_native(
    config: CoreConfig,
    keys: Arc<dyn DeviceKeys>,
    http: crate::NativeHttpClient,
) -> Result<NativeRuntime, RuntimeError> {
    let unavailable = || failure(RuntimeErrorCode::StorageUnavailable);
    let directory = PathBuf::from(config.data_dir);
    let prepared = directory.clone();
    let sealing = keys.clone();
    let (client_id, secrets) = tokio::task::spawn_blocking(move || {
        std::fs::create_dir_all(&prepared).map_err(|_| unavailable())?;
        let id = device_id(&prepared).map_err(|_| unavailable())?;
        let secrets = SealedSecrets::open(&prepared.join("secrets.sqlite"), Box::new(sealing))?;
        Ok::<_, RuntimeError>((id, secrets))
    })
    .await
    .map_err(|_| unavailable())??;
    let client = AuthClientConfig::new(client_id, ClientPlatform::Mobile, config.app_version)?;
    let client = match config.system {
        Some(system) => client.with_system(system)?,
        None => client,
    };
    let client = match config.only_answers {
        true => client.only_for_answers(),
        false => client,
    };
    let native =
        NativeRuntime::open_with_client(directory, Arc::new(secrets), client, http).await?;
    let biometrics = Arc::new(BoundBiometrics::new(keys));
    native.core().install_biometric_port(biometrics);
    Ok(native)
}

#[cfg(test)]
mod tests;
