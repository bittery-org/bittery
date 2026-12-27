//! Files on their way through the Worker: what the page sends along with a request, what goes back
//! with its answer, and the storage for encrypted content. JavaScript moves the bytes, and Core
//! decides everything about them. Dropping any of these tells JavaScript to let go.
use bittery_client_core as core;
use js_sys::Uint8Array;
use wasm_bindgen::prelude::*;
use zeroize::Zeroizing;

#[wasm_bindgen]
extern "C" {
    /// The file that comes with a request.
    pub type JsFileSource;
    /// An empty array is the end of the file.
    #[wasm_bindgen(method, catch)]
    async fn read(this: &JsFileSource, max_bytes: u32) -> Result<Uint8Array, JsValue>;

    /// The file that goes back with an answer.
    pub type JsFileTarget;
    #[wasm_bindgen(method, catch)]
    fn write(this: &JsFileTarget, bytes: Uint8Array) -> Result<(), JsValue>;
    #[wasm_bindgen(method, catch)]
    fn finish(this: &JsFileTarget) -> Result<(), JsValue>;
    #[wasm_bindgen(method)]
    fn discard(this: &JsFileTarget);

    pub type JsObjectStorage;
    #[wasm_bindgen(method)]
    fn download(this: &JsObjectStorage, url: String) -> JsDownload;
    #[wasm_bindgen(method)]
    fn upload(this: &JsObjectStorage, url: String) -> JsUpload;

    pub type JsDownload;
    /// `undefined` is the end.
    #[wasm_bindgen(method, catch)]
    async fn next(this: &JsDownload) -> Result<Option<Uint8Array>, JsValue>;
    #[wasm_bindgen(method)]
    fn cancel(this: &JsDownload);

    pub type JsUpload;
    #[wasm_bindgen(method, catch, js_name = write)]
    fn add(this: &JsUpload, bytes: Uint8Array) -> Result<(), JsValue>;
    /// Whether the storage confirmed it. Fails when it refused.
    #[wasm_bindgen(method, catch)]
    async fn send(this: &JsUpload) -> Result<js_sys::Boolean, JsValue>;
    #[wasm_bindgen(method)]
    fn cancel(this: &JsUpload);
}

struct Source(JsFileSource);
struct Target(JsFileTarget);
pub(crate) struct ObjectStorage(pub(crate) JsObjectStorage);
struct Download(JsDownload);
struct Upload(JsUpload);

impl Drop for Target {
    fn drop(&mut self) {
        self.0.discard();
    }
}

impl Drop for Download {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

impl Drop for Upload {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

pub(crate) fn request_file(
    source: Option<JsFileSource>,
    target: JsFileTarget,
) -> core::RequestFile {
    match source {
        Some(source) => core::RequestFile::Source(Box::new(Source(source))),
        None => core::RequestFile::Target(Box::new(Target(target))),
    }
}

#[async_trait::async_trait(?Send)]
impl core::FileSource for Source {
    async fn read(&mut self, max_bytes: usize) -> Result<Zeroizing<Vec<u8>>, core::RuntimeError> {
        let max_bytes = u32::try_from(max_bytes).unwrap_or(u32::MAX);
        let read = self.0.read(max_bytes).await;
        let read = read.map_err(|_| failure(core::RuntimeErrorCode::SourceFailure))?;
        let bytes = Zeroizing::new(read.to_vec());
        read.fill(0, 0, read.length());
        Ok(bytes)
    }
}

#[async_trait::async_trait(?Send)]
impl core::FileTarget for Target {
    async fn write(&mut self, bytes: &[u8]) -> Result<(), core::RuntimeError> {
        let written = self.0.write(Uint8Array::from(bytes));
        written.map_err(|_| failure(core::RuntimeErrorCode::SinkFailure))
    }

    fn finish(self: Box<Self>) -> Result<(), core::RuntimeError> {
        let finished = self.0.finish();
        finished.map_err(|_| failure(core::RuntimeErrorCode::SinkFailure))
    }
}

#[async_trait::async_trait(?Send)]
impl core::ObjectStorage for ObjectStorage {
    async fn download(
        &self,
        url: &str,
        pin: Option<core::TlsPin>,
    ) -> Result<Box<dyn core::ObjectDownload>, core::TransferFailed> {
        if pin.is_some() {
            return Err(core::TransferFailed::Unavailable);
        }
        Ok(Box::new(Download(self.0.download(url.to_owned()))))
    }

    async fn upload(
        &self,
        url: &str,
        pin: Option<core::TlsPin>,
    ) -> Result<Box<dyn core::ObjectUpload>, core::TransferFailed> {
        if pin.is_some() {
            return Err(core::TransferFailed::Unavailable);
        }
        Ok(Box::new(Upload(self.0.upload(url.to_owned()))))
    }
}

#[async_trait::async_trait(?Send)]
impl core::ObjectDownload for Download {
    async fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, core::TransferFailed> {
        let chunk = self
            .0
            .next()
            .await
            .map_err(|_| core::TransferFailed::Unavailable)?;
        Ok(chunk.map(|chunk| chunk.to_vec()))
    }
}

#[async_trait::async_trait(?Send)]
impl core::ObjectUpload for Upload {
    async fn write(&mut self, bytes: &[u8]) -> Result<(), core::TransferFailed> {
        let added = self.0.add(Uint8Array::from(bytes));
        added.map_err(|_| core::TransferFailed::Unavailable)
    }

    async fn finish(&mut self) -> Result<core::ObjectUploadOutcome, core::TransferFailed> {
        match self.0.send().await {
            Ok(confirmed) if confirmed.value_of() => Ok(core::ObjectUploadOutcome::Uploaded),
            Ok(_) => Ok(core::ObjectUploadOutcome::Unanswered),
            Err(_) => Err(core::TransferFailed::Unavailable),
        }
    }
}

fn failure(code: core::RuntimeErrorCode) -> core::RuntimeError {
    core::RuntimeError {
        code,
        message: "the host could not move a file".into(),
        team_page_problem: None,
    }
}
