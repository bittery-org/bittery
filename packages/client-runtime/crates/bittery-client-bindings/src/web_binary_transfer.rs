use crate::web_binary_transfer_abandonment::{invoke_armed, AbandonmentGuard, ControlStarter};
use crate::web_binary_transfer_control::{
    TransferControlRequest, TransferControlResponse, TransferHeaderControl,
};
use crate::web_binary_transfer_policy::{copy_validated_download_chunk, MAX_TRANSFER_CHUNK_BYTES};
use js_sys::{Function, Promise, Reflect, Uint8Array};
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

pub(crate) enum BinaryTransferFailure {
    Transient,
    Cancelled,
    Invariant,
}

pub(crate) struct JsBinaryTransferExecutor {
    executor: JsValue,
}

impl JsBinaryTransferExecutor {
    pub(crate) fn new(executor: JsValue) -> Result<Self, JsValue> {
        function(&executor, "invoke")?;
        function(&executor, "close")?;
        Ok(Self { executor })
    }

    pub(crate) async fn open_download(
        &self,
        transfer_id: String,
        url: String,
        headers: Vec<(String, String)>,
        max_response_bytes: u64,
        max_chunk_bytes: usize,
    ) -> Result<JsDownload, BinaryTransferFailure> {
        validate_max_chunk(max_chunk_bytes)?;
        let executor = self.executor.clone();
        let starter = Rc::new(JsControlStarter(self.executor.clone()));
        let invoked_transfer_id = transfer_id.clone();
        let (mut abandonment, response) =
            invoke_armed(starter, transfer_id.clone(), move || async move {
                invoke(
                    &executor,
                    TransferControlRequest::OpenDownload {
                        transfer_id: invoked_transfer_id,
                        url,
                        headers: controls(headers),
                        max_response_bytes: max_response_bytes.to_string(),
                        max_chunk_bytes: max_chunk_bytes as u32,
                    },
                )
                .await
            })
            .await;
        let response = response?;
        let has_bytes = response.bytes.is_some();
        match response.response {
            TransferControlResponse::DownloadOpened if !has_bytes => Ok(JsDownload {
                executor: self.executor.clone(),
                abandonment,
                transfer_id,
                max_chunk_bytes,
            }),
            other => {
                let failure = if has_bytes {
                    BinaryTransferFailure::Invariant
                } else {
                    classify(other)
                };
                if !matches!(failure, BinaryTransferFailure::Invariant) {
                    abandonment.complete();
                }
                Err(failure)
            }
        }
    }

    /// Destroys one named Account's spooled ciphertext.
    pub(crate) async fn delete_account(&self, account_id: String) -> Result<(), ()> {
        self.destroy(
            TransferControlRequest::DeleteAccount { account_id },
            TransferControlResponse::AccountDeleted,
        )
        .await
    }

    /// Destroys every Account's spooled ciphertext on this Device.
    pub(crate) async fn wipe_device(&self) -> Result<(), ()> {
        self.destroy(
            TransferControlRequest::WipeDevice,
            TransferControlResponse::DeviceWiped,
        )
        .await
    }

    /// Destruction converges only on the exact expected answer. A transient classification would
    /// be a lie here: the host either destroyed the named scope or it did not.
    async fn destroy(
        &self,
        request: TransferControlRequest,
        expected: TransferControlResponse,
    ) -> Result<(), ()> {
        let result = invoke(&self.executor, request).await.map_err(|_| ())?;
        if result.response == expected && result.bytes.is_none() {
            Ok(())
        } else {
            Err(())
        }
    }

    pub(crate) fn close(&self) {
        if let Ok(close) = function(&self.executor, "close") {
            let _ = close.call0(&self.executor);
        }
    }
}

pub(crate) struct JsDownload {
    executor: JsValue,
    transfer_id: String,
    max_chunk_bytes: usize,
    abandonment: AbandonmentGuard,
}

impl JsDownload {
    pub(crate) async fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, BinaryTransferFailure> {
        if self.abandonment.is_complete() {
            return Ok(None);
        }
        let result = invoke(
            &self.executor,
            TransferControlRequest::ReadDownloadChunk {
                transfer_id: self.transfer_id.clone(),
            },
        )
        .await?;
        match result.response {
            TransferControlResponse::DownloadChunk {
                byte_length,
                chunk_sha256,
            } => {
                let bytes = result.bytes.ok_or(BinaryTransferFailure::Invariant)?;
                let host_length = Reflect::get(&bytes, &JsValue::from_str("byteLength"))
                    .ok()
                    .and_then(|value| value.as_f64())
                    .filter(|value| value.is_finite() && *value >= 0.0 && value.fract() == 0.0)
                    .map(|value| value as usize)
                    .ok_or(BinaryTransferFailure::Invariant)?;
                copy_validated_download_chunk(
                    byte_length,
                    self.max_chunk_bytes,
                    &chunk_sha256,
                    host_length,
                    || Uint8Array::new(&bytes).to_vec(),
                )
                .map(Some)
                .map_err(|_| BinaryTransferFailure::Invariant)
            }
            TransferControlResponse::DownloadFinished => {
                if result.bytes.is_some() {
                    return Err(BinaryTransferFailure::Invariant);
                }
                self.abandonment.complete();
                Ok(None)
            }
            other => {
                let failure = classify(other);
                if !matches!(failure, BinaryTransferFailure::Invariant) {
                    self.abandonment.complete();
                }
                Err(failure)
            }
        }
    }

    pub(crate) async fn cancel(&mut self) -> Result<(), BinaryTransferFailure> {
        if self.abandonment.is_complete() {
            return Ok(());
        }
        let response = invoke(
            &self.executor,
            TransferControlRequest::CancelTransfer {
                transfer_id: self.transfer_id.clone(),
            },
        )
        .await?;
        self.abandonment.complete();
        if response.response != TransferControlResponse::Cancelled || response.bytes.is_some() {
            return Err(BinaryTransferFailure::Invariant);
        }
        Ok(())
    }
}

struct JsControlStarter(JsValue);

impl ControlStarter for JsControlStarter {
    fn start(&self, request: TransferControlRequest) {
        let _ = start_invoke(&self.0, request);
    }
}

struct ControlResult {
    response: TransferControlResponse,
    bytes: Option<JsValue>,
}

async fn invoke(
    executor: &JsValue,
    request: TransferControlRequest,
) -> Result<ControlResult, BinaryTransferFailure> {
    let promise = start_invoke(executor, request)?;
    let result = JsFuture::from(promise)
        .await
        .map_err(|_| BinaryTransferFailure::Invariant)?;
    let response_json = Reflect::get(&result, &JsValue::from_str("controlResponseJson"))
        .ok()
        .and_then(|value| value.as_string())
        .ok_or(BinaryTransferFailure::Invariant)?;
    let response =
        serde_json::from_str(&response_json).map_err(|_| BinaryTransferFailure::Invariant)?;
    let bytes = Reflect::get(&result, &JsValue::from_str("bytes"))
        .ok()
        .filter(|value| !value.is_undefined());
    Ok(ControlResult { response, bytes })
}

fn start_invoke(
    executor: &JsValue,
    request: TransferControlRequest,
) -> Result<Promise, BinaryTransferFailure> {
    let invoke = function(executor, "invoke").map_err(|_| BinaryTransferFailure::Invariant)?;
    let request = serde_json::to_string(&request).map_err(|_| BinaryTransferFailure::Invariant)?;
    let promise = invoke
        .call1(executor, &JsValue::from_str(&request))
        .map_err(|_| BinaryTransferFailure::Invariant)?
        .dyn_into::<Promise>()
        .map_err(|_| BinaryTransferFailure::Invariant)?;
    Ok(promise)
}

fn function(value: &JsValue, name: &str) -> Result<Function, JsValue> {
    Reflect::get(value, &JsValue::from_str(name))?.dyn_into::<Function>()
}

fn controls(headers: Vec<(String, String)>) -> Vec<TransferHeaderControl> {
    headers
        .into_iter()
        .map(|(name, value)| TransferHeaderControl { name, value })
        .collect()
}

fn validate_max_chunk(max_chunk_bytes: usize) -> Result<(), BinaryTransferFailure> {
    if max_chunk_bytes == 0 || max_chunk_bytes > MAX_TRANSFER_CHUNK_BYTES {
        return Err(BinaryTransferFailure::Invariant);
    }
    Ok(())
}

fn classify(response: TransferControlResponse) -> BinaryTransferFailure {
    match response {
        TransferControlResponse::NetworkFailure
        | TransferControlResponse::HttpFailure { .. }
        | TransferControlResponse::ResponseTooLarge => BinaryTransferFailure::Transient,
        TransferControlResponse::Cancelled => BinaryTransferFailure::Cancelled,
        _ => BinaryTransferFailure::Invariant,
    }
}
