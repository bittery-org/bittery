use bittery_client_core::AttachmentTransferError;
use std::cell::Cell;

#[derive(Clone, Copy)]
enum TransferFailureClass {
    Transient,
    Cancelled,
    Invariant,
}

struct OnceFlag(Cell<bool>);

impl OnceFlag {
    fn new() -> Self {
        Self(Cell::new(false))
    }

    fn take(&self) -> bool {
        !self.0.replace(true)
    }
}

fn bridge_transfer_error(failure: TransferFailureClass) -> AttachmentTransferError {
    match failure {
        TransferFailureClass::Transient | TransferFailureClass::Cancelled => {
            AttachmentTransferError::Transient
        }
        TransferFailureClass::Invariant => AttachmentTransferError::Invariant,
    }
}

struct TransferIds {
    prefix: [u8; 16],
    next: Cell<u64>,
}

struct DownloadControlInput {
    transfer_id: String,
    url: String,
    headers: Vec<(String, String)>,
    max_response_bytes: u64,
    max_chunk_bytes: u32,
}

fn download_control_input(
    transfer_id: String,
    request: bittery_client_core::AttachmentDownloadBinaryRequest,
) -> DownloadControlInput {
    DownloadControlInput {
        transfer_id,
        url: request.download_url,
        headers: request.headers,
        max_response_bytes: request.max_response_bytes,
        max_chunk_bytes: request.max_chunk_bytes,
    }
}

fn exact_surface_names(mut actual: Vec<String>, expected: &[&str]) -> bool {
    actual.sort();
    let mut expected = expected
        .iter()
        .map(|name| (*name).to_owned())
        .collect::<Vec<_>>();
    expected.sort();
    actual == expected
}

impl TransferIds {
    fn from_prefix(prefix: [u8; 16]) -> Self {
        Self {
            prefix,
            next: Cell::new(0),
        }
    }

    fn next(&self) -> Result<String, AttachmentTransferError> {
        let sequence = self.next.get();
        self.next.set(
            sequence
                .checked_add(1)
                .ok_or(AttachmentTransferError::Invariant)?,
        );
        Ok(format!("{}-{sequence:016x}", hex(&self.prefix)))
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut encoded = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut encoded, "{byte:02x}").expect("writing to a String cannot fail");
    }
    encoded
}

#[cfg(target_arch = "wasm32")]
#[allow(
    clippy::arc_with_non_send_sync,
    reason = "Core's facade owns Arc ports while the Web composition is confined to one Worker"
)]
mod wasm {
    use super::{
        bridge_transfer_error, download_control_input, exact_surface_names, OnceFlag,
        TransferFailureClass, TransferIds,
    };
    use crate::{
        web_binary_transfer::{BinaryTransferFailure, JsBinaryTransferExecutor, JsDownload},
        web_binary_transfer_policy::MAX_TRANSFER_CHUNK_BYTES,
    };
    use async_trait::async_trait;
    use bittery_client_core as core;
    use js_sys::{ArrayBuffer, Function, Promise, Reflect, Uint8Array};
    use std::sync::Arc;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use zeroize::Zeroizing;

    fn binary_error(failure: BinaryTransferFailure) -> core::AttachmentTransferError {
        bridge_transfer_error(match failure {
            BinaryTransferFailure::Transient => TransferFailureClass::Transient,
            BinaryTransferFailure::Cancelled => TransferFailureClass::Cancelled,
            BinaryTransferFailure::Invariant => TransferFailureClass::Invariant,
        })
    }

    use crate::web_binary_transfer_control::{
        AttachmentDownloadSinkAnswer as SinkAnswer, AttachmentDownloadSinkControl as SinkControl,
        AttachmentUploadSourceAnswer as SourceAnswer,
        AttachmentUploadSourceControl as SourceControl,
    };

    fn parse_source_answer(json: &str) -> Result<SourceAnswer, ()> {
        let value: serde_json::Value = serde_json::from_str(json).map_err(|_| ())?;
        let serde_json::Value::Object(fields) = &value else {
            return Err(());
        };
        if fields.len() != 1 || !fields.get("type").is_some_and(serde_json::Value::is_string) {
            return Err(());
        }
        serde_json::from_value(value).map_err(|_| ())
    }

    #[derive(Clone)]
    struct JsAttachmentUploadSourcePort {
        executor: JsValue,
        take_binary: Function,
    }
    impl JsAttachmentUploadSourcePort {
        fn new(executor: JsValue, take_binary: Function) -> Result<Self, JsValue> {
            validate_exact_surface(&executor, &["invoke"])?;
            Ok(Self {
                executor,
                take_binary,
            })
        }
        async fn invoke(
            &self,
            control: SourceControl,
        ) -> Result<(SourceAnswer, Option<Zeroizing<Vec<u8>>>), core::AttachmentUploadSourceError>
        {
            let json = serde_json::to_string(&control)
                .map_err(|_| core::AttachmentUploadSourceError::Invariant)?;
            let invoke = function(&self.executor, "invoke")
                .map_err(|_| core::AttachmentUploadSourceError::Invariant)?;
            let promise = invoke
                .call1(&self.executor, &JsValue::from_str(&json))
                .map_err(|_| core::AttachmentUploadSourceError::Source)?
                .dyn_into::<Promise>()
                .map_err(|_| core::AttachmentUploadSourceError::Invariant)?;
            let value = JsFuture::from(promise)
                .await
                .map_err(|_| core::AttachmentUploadSourceError::Source)?;
            let binary_value = Reflect::get(&value, &JsValue::from_str("binaryChunk"))
                .map_err(|_| core::AttachmentUploadSourceError::Invariant)?;
            let binary = if binary_value.is_undefined() {
                None
            } else {
                // The captured-intrinsic host helper validates, copies, and wipes the untrusted
                // source synchronously. Rust only ever constructs a fresh view over its returned
                // owned ArrayBuffer, so js_sys never consults hostile typed-array metadata.
                let backing = self
                    .take_binary
                    .call1(&JsValue::UNDEFINED, &binary_value)
                    .map_err(|_| core::AttachmentUploadSourceError::Invariant)?;
                if backing.is_undefined() {
                    return Err(core::AttachmentUploadSourceError::Invariant);
                }
                let backing = backing
                    .dyn_into::<ArrayBuffer>()
                    .map_err(|_| core::AttachmentUploadSourceError::Invariant)?;
                let bytes = Uint8Array::new(&backing);
                let owned = Zeroizing::new(bytes.to_vec());
                let wipe_length = u32::try_from(owned.len())
                    .map_err(|_| core::AttachmentUploadSourceError::Invariant)?;
                bytes.fill(0, 0, wipe_length);
                Some(owned)
            };
            let expected_fields = if binary.is_some() {
                &["binaryChunk", "controlResponseJson"][..]
            } else {
                &["controlResponseJson"][..]
            };
            if !has_exact_value_fields(&value, expected_fields) {
                return Err(core::AttachmentUploadSourceError::Invariant);
            }
            let answer_json = Reflect::get(&value, &JsValue::from_str("controlResponseJson"))
                .map_err(|_| core::AttachmentUploadSourceError::Invariant)?
                .as_string()
                .ok_or(core::AttachmentUploadSourceError::Invariant)?;
            let answer = parse_source_answer(&answer_json)
                .map_err(|_| core::AttachmentUploadSourceError::Invariant)?;
            if (answer == SourceAnswer::Chunk) != binary.is_some() {
                return Err(core::AttachmentUploadSourceError::Invariant);
            }
            match answer {
                SourceAnswer::SourceFailure => Err(core::AttachmentUploadSourceError::Source),
                SourceAnswer::Cancelled => Err(core::AttachmentUploadSourceError::Cancelled),
                SourceAnswer::InvariantViolation => {
                    Err(core::AttachmentUploadSourceError::Invariant)
                }
                answer => Ok((answer, binary)),
            }
        }
    }
    struct JsAttachmentUploadSource {
        port: Arc<JsAttachmentUploadSourcePort>,
        capability_id: String,
    }
    #[async_trait(?Send)]
    impl core::AttachmentUploadSource for JsAttachmentUploadSource {
        async fn begin(
            &mut self,
            cancellation: core::RequestCancellation,
        ) -> Result<(), core::AttachmentUploadSourceError> {
            if cancellation.is_cancelled() {
                Err(core::AttachmentUploadSourceError::Cancelled)
            } else {
                Ok(())
            }
        }
        async fn next_chunk(
            &mut self,
            cancellation: core::RequestCancellation,
        ) -> Result<Option<Vec<u8>>, core::AttachmentUploadSourceError> {
            let port = Arc::clone(&self.port);
            let capability_id = self.capability_id.clone();
            let read = port.invoke(SourceControl::Read {
                capability_id: self.capability_id.clone(),
                max_bytes: MAX_TRANSFER_CHUNK_BYTES as u32,
            });
            tokio::pin!(read);
            let (answer, binary) = tokio::select! {
                biased;
                () = cancellation.cancelled() => {
                    let cleanup = port.invoke(SourceControl::Close {
                        capability_id,
                    });
                    let (read_result, cleanup_result) = tokio::join!(read, cleanup);
                    drop(read_result);
                    let _ = cleanup_result;
                    return Err(core::AttachmentUploadSourceError::Cancelled);
                }
                result = &mut read => result?,
            };
            match (answer, binary) {
                (SourceAnswer::Chunk, Some(mut bytes))
                    if !bytes.is_empty() && bytes.len() <= MAX_TRANSFER_CHUNK_BYTES =>
                {
                    Ok(Some(std::mem::take(&mut *bytes)))
                }
                (SourceAnswer::End, None) => Ok(None),
                _ => Err(core::AttachmentUploadSourceError::Invariant),
            }
        }
        async fn close(&mut self) -> Result<(), core::AttachmentUploadSourceError> {
            match self
                .port
                .invoke(SourceControl::Close {
                    capability_id: self.capability_id.clone(),
                })
                .await?
                .0
            {
                SourceAnswer::Closed => Ok(()),
                _ => Err(core::AttachmentUploadSourceError::Invariant),
            }
        }
    }
    #[async_trait(?Send)]
    impl core::AttachmentUploadSourcePort for JsAttachmentUploadSourcePort {
        async fn claim(
            &self,
            account_id: &core::AccountId,
            vault_id: &str,
            item_id: &str,
            name: &str,
            content_type: &str,
            capability_id: &str,
            expected_bytes: u64,
        ) -> Result<Box<dyn core::AttachmentUploadSource>, core::AttachmentUploadSourceError>
        {
            let identity = (
                account_id.as_str().to_owned(),
                item_id.to_owned(),
                name.to_owned(),
                content_type.to_owned(),
                capability_id.to_owned(),
            );
            match self
                .invoke(SourceControl::Claim {
                    account_id: identity.0.clone(),
                    vault_id: vault_id.to_owned(),
                    item_id: identity.1.clone(),
                    name: identity.2.clone(),
                    content_type: identity.3.clone(),
                    capability_id: identity.4.clone(),
                    expected_bytes: expected_bytes.to_string(),
                })
                .await?
                .0
            {
                SourceAnswer::Claimed => {}
                _ => return Err(core::AttachmentUploadSourceError::Invariant),
            }
            Ok(Box::new(JsAttachmentUploadSource {
                port: Arc::new(self.clone()),
                capability_id: identity.4,
            }))
        }
        async fn retire_account(
            &self,
            account_id: &core::AccountId,
        ) -> Result<(), core::AttachmentUploadSourceError> {
            match self
                .invoke(SourceControl::RetireAccount {
                    account_id: account_id.as_str().to_owned(),
                })
                .await?
                .0
            {
                SourceAnswer::Retired => Ok(()),
                _ => Err(core::AttachmentUploadSourceError::Invariant),
            }
        }
        async fn complete_account_retirement(
            &self,
            account_id: &core::AccountId,
        ) -> Result<(), core::AttachmentUploadSourceError> {
            match self
                .invoke(SourceControl::CompleteAccountRetirement {
                    account_id: account_id.as_str().to_owned(),
                })
                .await?
                .0
            {
                SourceAnswer::RetirementCompleted => Ok(()),
                _ => Err(core::AttachmentUploadSourceError::Invariant),
            }
        }
        async fn retire_vaults(
            &self,
            account_id: &core::AccountId,
            vault_ids: &[String],
        ) -> Result<(), core::AttachmentUploadSourceError> {
            match self
                .invoke(SourceControl::RetireVaults {
                    account_id: account_id.as_str().to_owned(),
                    vault_ids: vault_ids.to_vec(),
                })
                .await?
                .0
            {
                SourceAnswer::Retired => Ok(()),
                _ => Err(core::AttachmentUploadSourceError::Invariant),
            }
        }
        async fn complete_vault_retirement(
            &self,
            account_id: &core::AccountId,
            vault_ids: &[String],
        ) -> Result<(), core::AttachmentUploadSourceError> {
            match self
                .invoke(SourceControl::CompleteVaultRetirement {
                    account_id: account_id.as_str().to_owned(),
                    vault_ids: vault_ids.to_vec(),
                })
                .await?
                .0
            {
                SourceAnswer::RetirementCompleted => Ok(()),
                _ => Err(core::AttachmentUploadSourceError::Invariant),
            }
        }
        async fn forget_account_vault_retirements(
            &self,
            account_id: &core::AccountId,
        ) -> Result<(), core::AttachmentUploadSourceError> {
            match self
                .invoke(SourceControl::ForgetAccountVaultRetirements {
                    account_id: account_id.as_str().to_owned(),
                })
                .await?
                .0
            {
                SourceAnswer::RetirementCompleted => Ok(()),
                _ => Err(core::AttachmentUploadSourceError::Invariant),
            }
        }
        async fn retire_runtime(&self) -> Result<(), core::AttachmentUploadSourceError> {
            match self.invoke(SourceControl::RetireRuntime).await?.0 {
                SourceAnswer::Retired => Ok(()),
                _ => Err(core::AttachmentUploadSourceError::Invariant),
            }
        }
    }

    #[derive(Clone)]
    struct JsForegroundUploadTransfer {
        executor: JsValue,
    }
    struct JsForegroundUpload {
        executor: JsValue,
        transfer_id: String,
    }
    #[async_trait(?Send)]
    impl core::AttachmentUploadBinary for JsForegroundUpload {
        async fn write(
            &mut self,
            bytes: &[u8],
            cancellation: core::RequestCancellation,
        ) -> Result<(), core::AttachmentTransferError> {
            let function = function(&self.executor, "writeForegroundUpload")
                .map_err(|_| core::AttachmentTransferError::Invariant)?;
            let promise = function
                .call2(
                    &self.executor,
                    &JsValue::from_str(&self.transfer_id),
                    &Uint8Array::from(bytes).into(),
                )
                .map_err(|_| core::AttachmentTransferError::Invariant)?
                .dyn_into::<Promise>()
                .map_err(|_| core::AttachmentTransferError::Invariant)?;
            let operation = JsFuture::from(promise);
            tokio::pin!(operation);
            tokio::select! {
                biased;
                () = cancellation.cancelled() => {
                    let cleanup = abort_foreground_upload(&self.executor, &self.transfer_id);
                    let (operation_result, cleanup_result) = tokio::join!(operation, cleanup);
                    let _ = operation_result;
                    cleanup_result?;
                    Err(core::AttachmentTransferError::Transient)
                }
                result = &mut operation => result.map(|_| ()).map_err(|_| core::AttachmentTransferError::Invariant),
            }
        }
        async fn finish(
            &mut self,
            digest: &str,
            cancellation: core::RequestCancellation,
        ) -> Result<core::AttachmentUploadBinaryOutcome, core::AttachmentTransferError> {
            let function = function(&self.executor, "finishForegroundUpload")
                .map_err(|_| core::AttachmentTransferError::Invariant)?;
            let promise = function
                .call2(
                    &self.executor,
                    &JsValue::from_str(&self.transfer_id),
                    &JsValue::from_str(digest),
                )
                .map_err(|_| core::AttachmentTransferError::Invariant)?
                .dyn_into::<Promise>()
                .map_err(|_| core::AttachmentTransferError::Invariant)?;
            let operation = JsFuture::from(promise);
            tokio::pin!(operation);
            let value = tokio::select! {
                biased;
                () = cancellation.cancelled() => {
                    let cleanup = abort_foreground_upload(&self.executor, &self.transfer_id);
                    let (operation_result, cleanup_result) = tokio::join!(operation, cleanup);
                    let _ = operation_result;
                    cleanup_result?;
                    return Ok(core::AttachmentUploadBinaryOutcome::Cancelled);
                }
                result = &mut operation => result.map_err(|_| core::AttachmentTransferError::Invariant)?,
            };
            parse_foreground_upload_outcome(&value)
        }
        async fn abort(&mut self) -> Result<(), core::AttachmentTransferError> {
            abort_foreground_upload(&self.executor, &self.transfer_id).await
        }
    }

    async fn abort_foreground_upload(
        executor: &JsValue,
        transfer_id: &str,
    ) -> Result<(), core::AttachmentTransferError> {
        let promise = function(executor, "abortForegroundUpload")
            .and_then(|function| function.call1(executor, &JsValue::from_str(transfer_id)))
            .map_err(|_| core::AttachmentTransferError::Invariant)?
            .dyn_into::<Promise>()
            .map_err(|_| core::AttachmentTransferError::Invariant)?;
        JsFuture::from(promise)
            .await
            .map(|_| ())
            .map_err(|_| core::AttachmentTransferError::Transient)
    }

    fn parse_foreground_upload_outcome(
        value: &JsValue,
    ) -> Result<core::AttachmentUploadBinaryOutcome, core::AttachmentTransferError> {
        let kind = Reflect::get(value, &JsValue::from_str("type"))
            .map_err(|_| core::AttachmentTransferError::Invariant)?
            .as_string()
            .ok_or(core::AttachmentTransferError::Invariant)?;
        match kind.as_str() {
            "uploaded" if has_exact_value_fields(value, &["type", "ciphertextSha256"]) => {
                let ciphertext_sha256 = Reflect::get(value, &JsValue::from_str("ciphertextSha256"))
                    .map_err(|_| core::AttachmentTransferError::Invariant)?
                    .as_string()
                    .ok_or(core::AttachmentTransferError::Invariant)?;
                Ok(core::AttachmentUploadBinaryOutcome::Uploaded { ciphertext_sha256 })
            }
            "notDispatched" if has_exact_value_fields(value, &["type"]) => {
                Ok(core::AttachmentUploadBinaryOutcome::NotDispatched)
            }
            "rejected" if has_exact_value_fields(value, &["type", "status"]) => {
                let status = Reflect::get(value, &JsValue::from_str("status"))
                    .map_err(|_| core::AttachmentTransferError::Invariant)?
                    .as_f64()
                    .filter(|status| status.fract() == 0.0 && (300.0..=599.0).contains(status))
                    .ok_or(core::AttachmentTransferError::Invariant)?;
                Ok(core::AttachmentUploadBinaryOutcome::Rejected {
                    status: status as u16,
                })
            }
            "ambiguous" if has_exact_value_fields(value, &["type"]) => {
                Ok(core::AttachmentUploadBinaryOutcome::Ambiguous)
            }
            "cancelled" if has_exact_value_fields(value, &["type"]) => {
                Ok(core::AttachmentUploadBinaryOutcome::Cancelled)
            }
            _ => Err(core::AttachmentTransferError::Invariant),
        }
    }

    fn has_exact_value_fields(value: &JsValue, expected: &[&str]) -> bool {
        if value.is_null() || value.is_undefined() || !value.is_object() {
            return false;
        }
        let Ok(keys) = Reflect::own_keys(value) else {
            return false;
        };
        let actual: Vec<String> = keys.iter().filter_map(|key| key.as_string()).collect();
        actual.len() == keys.length() as usize && exact_surface_names(actual, expected)
    }
    #[async_trait(?Send)]
    impl core::AttachmentUploadTransferPort for JsForegroundUploadTransfer {
        async fn open(
            &self,
            account_id: &core::AccountId,
            attachment_id: &str,
            upload_url: &str,
            expected_bytes: u64,
            cancellation: core::RequestCancellation,
        ) -> Result<Box<dyn core::AttachmentUploadBinary>, core::AttachmentTransferError> {
            let bytes = u32::try_from(expected_bytes)
                .map_err(|_| core::AttachmentTransferError::Invariant)?;
            let begin = function(&self.executor, "beginForegroundUpload")
                .map_err(|_| core::AttachmentTransferError::Invariant)?;
            let id = begin
                .call4(
                    &self.executor,
                    &JsValue::from_str(account_id.as_str()),
                    &JsValue::from_str(attachment_id),
                    &JsValue::from_str(upload_url),
                    &JsValue::from_f64(f64::from(bytes)),
                )
                .map_err(|_| core::AttachmentTransferError::Invariant)?
                .as_string()
                .ok_or(core::AttachmentTransferError::Invariant)?;
            let upload = JsForegroundUpload {
                executor: self.executor.clone(),
                transfer_id: id,
            };
            if cancellation.is_cancelled() {
                abort_foreground_upload(&upload.executor, &upload.transfer_id).await?;
                return Err(core::AttachmentTransferError::Transient);
            }
            Ok(Box::new(upload))
        }
    }

    #[derive(Clone)]
    struct JsAttachmentDownloadSinkPort {
        executor: JsValue,
    }

    impl JsAttachmentDownloadSinkPort {
        fn new(executor: JsValue) -> Result<Self, JsValue> {
            validate_exact_surface(&executor, &["invoke"])?;
            Ok(Self { executor })
        }

        async fn invoke(
            &self,
            request: SinkControl,
            bytes: Option<&[u8]>,
        ) -> Result<SinkAnswer, core::AttachmentDownloadSinkError> {
            let invoke = function(&self.executor, "invoke")
                .map_err(|_| core::AttachmentDownloadSinkError::Invariant)?;
            let request = serde_json::to_string(&request)
                .map_err(|_| core::AttachmentDownloadSinkError::Invariant)?;
            let binary = bytes
                .map(Uint8Array::from)
                .map(JsValue::from)
                .unwrap_or(JsValue::UNDEFINED);
            let value = invoke
                .call2(&self.executor, &JsValue::from_str(&request), &binary)
                .map_err(|_| core::AttachmentDownloadSinkError::Sink)?
                .dyn_into::<Promise>()
                .map_err(|_| core::AttachmentDownloadSinkError::Invariant)?;
            let answer = JsFuture::from(value)
                .await
                .map_err(|_| core::AttachmentDownloadSinkError::Sink)?
                .as_string()
                .ok_or(core::AttachmentDownloadSinkError::Invariant)?;
            let answer: SinkAnswer = serde_json::from_str(&answer)
                .map_err(|_| core::AttachmentDownloadSinkError::Invariant)?;
            match answer {
                SinkAnswer::SinkFailure => Err(core::AttachmentDownloadSinkError::Sink),
                SinkAnswer::Cancelled => Err(core::AttachmentDownloadSinkError::Cancelled),
                SinkAnswer::InvariantViolation => Err(core::AttachmentDownloadSinkError::Invariant),
                answer => Ok(answer),
            }
        }
    }

    struct JsAttachmentDownloadSink {
        port: Arc<JsAttachmentDownloadSinkPort>,
        account_id: String,
        vault_id: String,
        attachment_id: String,
        capability_id: String,
    }

    #[async_trait(?Send)]
    impl core::AttachmentDownloadSink for JsAttachmentDownloadSink {
        async fn begin(&mut self) -> Result<(), core::AttachmentDownloadSinkError> {
            match self
                .port
                .invoke(
                    SinkControl::Begin {
                        account_id: self.account_id.clone(),
                        vault_id: self.vault_id.clone(),
                        attachment_id: self.attachment_id.clone(),
                        capability_id: self.capability_id.clone(),
                        request_scope: self.capability_id.clone(),
                    },
                    None,
                )
                .await?
            {
                SinkAnswer::Begun => Ok(()),
                _ => Err(core::AttachmentDownloadSinkError::Invariant),
            }
        }

        async fn write(&mut self, bytes: &[u8]) -> Result<(), core::AttachmentDownloadSinkError> {
            match self
                .port
                .invoke(
                    SinkControl::Write {
                        capability_id: self.capability_id.clone(),
                    },
                    Some(bytes),
                )
                .await?
            {
                SinkAnswer::Written => Ok(()),
                _ => Err(core::AttachmentDownloadSinkError::Invariant),
            }
        }

        async fn commit(&mut self) -> Result<(), core::AttachmentDownloadSinkError> {
            let answer = self
                .port
                .invoke(
                    SinkControl::Commit {
                        capability_id: self.capability_id.clone(),
                    },
                    None,
                )
                .await?;
            match answer {
                SinkAnswer::Committed => Ok(()),
                _ => Err(core::AttachmentDownloadSinkError::Invariant),
            }
        }

        async fn discard(&mut self) -> Result<(), core::AttachmentDownloadSinkError> {
            match self
                .port
                .invoke(
                    SinkControl::Discard {
                        capability_id: self.capability_id.clone(),
                    },
                    None,
                )
                .await?
            {
                SinkAnswer::Discarded => Ok(()),
                _ => Err(core::AttachmentDownloadSinkError::Invariant),
            }
        }
    }

    #[async_trait(?Send)]
    impl core::AttachmentDownloadSinkPort for JsAttachmentDownloadSinkPort {
        fn claim(
            &self,
            account_id: &core::AccountId,
            vault_id: &str,
            attachment_id: &str,
            capability_id: &str,
        ) -> Result<Box<dyn core::AttachmentDownloadSink>, core::AttachmentDownloadSinkError>
        {
            Ok(Box::new(JsAttachmentDownloadSink {
                port: Arc::new(self.clone()),
                account_id: account_id.as_str().to_owned(),
                vault_id: vault_id.to_owned(),
                attachment_id: attachment_id.to_owned(),
                capability_id: capability_id.to_owned(),
            }))
        }

        async fn retire_account(
            &self,
            account_id: &core::AccountId,
        ) -> Result<(), core::AttachmentDownloadSinkError> {
            match self
                .invoke(
                    SinkControl::RetireAccount {
                        account_id: account_id.as_str().to_owned(),
                    },
                    None,
                )
                .await?
            {
                SinkAnswer::Retired => Ok(()),
                _ => Err(core::AttachmentDownloadSinkError::Invariant),
            }
        }

        async fn complete_account_retirement(
            &self,
            account_id: &core::AccountId,
        ) -> Result<(), core::AttachmentDownloadSinkError> {
            match self
                .invoke(
                    SinkControl::CompleteAccountRetirement {
                        account_id: account_id.as_str().to_owned(),
                    },
                    None,
                )
                .await?
            {
                SinkAnswer::RetirementCompleted => Ok(()),
                _ => Err(core::AttachmentDownloadSinkError::Invariant),
            }
        }

        async fn retire_vaults(
            &self,
            account_id: &core::AccountId,
            vault_ids: &[String],
        ) -> Result<(), core::AttachmentDownloadSinkError> {
            match self
                .invoke(
                    SinkControl::RetireVaults {
                        account_id: account_id.as_str().to_owned(),
                        vault_ids: vault_ids.to_vec(),
                    },
                    None,
                )
                .await?
            {
                SinkAnswer::Retired => Ok(()),
                _ => Err(core::AttachmentDownloadSinkError::Invariant),
            }
        }
        async fn complete_vault_retirement(
            &self,
            account_id: &core::AccountId,
            vault_ids: &[String],
        ) -> Result<(), core::AttachmentDownloadSinkError> {
            match self
                .invoke(
                    SinkControl::CompleteVaultRetirement {
                        account_id: account_id.as_str().to_owned(),
                        vault_ids: vault_ids.to_vec(),
                    },
                    None,
                )
                .await?
            {
                SinkAnswer::RetirementCompleted => Ok(()),
                _ => Err(core::AttachmentDownloadSinkError::Invariant),
            }
        }
        async fn forget_account_vault_retirements(
            &self,
            account_id: &core::AccountId,
        ) -> Result<(), core::AttachmentDownloadSinkError> {
            match self
                .invoke(
                    SinkControl::ForgetAccountVaultRetirements {
                        account_id: account_id.as_str().to_owned(),
                    },
                    None,
                )
                .await?
            {
                SinkAnswer::RetirementCompleted => Ok(()),
                _ => Err(core::AttachmentDownloadSinkError::Invariant),
            }
        }
        async fn retire_runtime(&self) -> Result<(), core::AttachmentDownloadSinkError> {
            match self.invoke(SinkControl::RetireRuntime, None).await? {
                SinkAnswer::Retired => Ok(()),
                _ => Err(core::AttachmentDownloadSinkError::Invariant),
            }
        }
    }

    pub(crate) struct JsAttachmentDownloadTransfer {
        executor: Arc<JsBinaryTransferExecutor>,
        transfer_ids: TransferIds,
    }

    impl JsAttachmentDownloadTransfer {
        fn new(executor: Arc<JsBinaryTransferExecutor>) -> Result<Self, JsValue> {
            let mut prefix = [0_u8; 16];
            getrandom::fill(&mut prefix)
                .map_err(|_| JsValue::from_str("Binary transfer identity is unavailable"))?;
            Ok(Self {
                executor,
                transfer_ids: TransferIds::from_prefix(prefix),
            })
        }
    }

    struct Download(JsDownload);

    #[async_trait(?Send)]
    impl core::AttachmentDownloadBinary for Download {
        async fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, core::AttachmentTransferError> {
            self.0.next_chunk().await.map_err(binary_error)
        }
    }

    #[async_trait(?Send)]
    impl core::AttachmentDownloadTransferPort for JsAttachmentDownloadTransfer {
        async fn open(
            &self,
            request: core::AttachmentDownloadBinaryRequest,
        ) -> Result<Box<dyn core::AttachmentDownloadBinary>, core::AttachmentTransferError>
        {
            let transfer_id = self.transfer_ids.next()?;
            let input = download_control_input(transfer_id, request);
            let max_chunk_bytes = usize::try_from(input.max_chunk_bytes)
                .map_err(|_| core::AttachmentTransferError::Invariant)?;
            self.executor
                .open_download(
                    input.transfer_id,
                    input.url,
                    input.headers,
                    input.max_response_bytes,
                    max_chunk_bytes,
                )
                .await
                .map(|handle| Box::new(Download(handle)) as Box<dyn core::AttachmentDownloadBinary>)
                .map_err(binary_error)
        }
    }

    fn validate_exact_surface(value: &JsValue, expected: &[&str]) -> Result<(), JsValue> {
        if value.is_null() || value.is_undefined() || !value.is_object() {
            return Err(JsValue::from_str("Attachment host surface is invalid"));
        }
        let keys = Reflect::own_keys(value)?;
        let actual: Vec<String> = keys.iter().filter_map(|key| key.as_string()).collect();
        if actual.len() != keys.length() as usize {
            return Err(JsValue::from_str("Attachment host surface is invalid"));
        }
        if !exact_surface_names(actual, expected) {
            return Err(JsValue::from_str("Attachment host surface is invalid"));
        }
        for name in expected {
            function(value, name)?;
        }
        Ok(())
    }

    fn function(value: &JsValue, name: &str) -> Result<Function, JsValue> {
        Reflect::get(value, &JsValue::from_str(name))?.dyn_into::<Function>()
    }

    /// The Runtime's host-cleanup phase over the one production owner of the ciphertext spool.
    ///
    /// Only this executor holds the OPFS spool root, so the destructive scopes travel the same
    /// closed transfer-control seam as an upload. Runtime policy stays in Rust: the host answers
    /// the exact scope it destroyed or it answers nothing this phase can accept.
    struct JsSpoolTeardown(Arc<JsBinaryTransferExecutor>);

    #[async_trait(?Send)]
    impl core::TeardownHostCleanup for JsSpoolTeardown {
        async fn invoke(
            &self,
            request: core::TeardownHostCleanupRequest,
        ) -> Result<core::TeardownHostCleanupResponse, core::RuntimeError> {
            let (destroyed, answer) = match request {
                core::TeardownHostCleanupRequest::DeleteAccount { account_id } => (
                    self.0.delete_account(account_id.as_str().to_owned()).await,
                    core::TeardownHostCleanupResponse::AccountDeleted,
                ),
                core::TeardownHostCleanupRequest::WipeDevice => (
                    self.0.wipe_device().await,
                    core::TeardownHostCleanupResponse::DeviceWiped,
                ),
            };
            destroyed.map(|()| answer).map_err(|()| core::RuntimeError {
                team_page_problem: None,
                code: core::RuntimeErrorCode::InvariantViolation,
                message: "Ciphertext spool cleanup failed".into(),
            })
        }
    }

    pub(crate) struct WebAttachmentResources {
        binary: Arc<JsBinaryTransferExecutor>,
        closed: OnceFlag,
    }

    impl WebAttachmentResources {
        pub(crate) fn close(&self) {
            if !self.closed.take() {
                return;
            }
            self.binary.close();
        }
    }

    impl Drop for WebAttachmentResources {
        fn drop(&mut self) {
            self.close();
        }
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "the one fixed Web composition receives each primitive host executor explicitly"
    )]
    pub(crate) fn configured_runtime(
        replica: Arc<dyn core::SerializedReplicaExecutor>,
        platform: Arc<dyn core::SerializedPlatformStorageExecutor>,
        http: Arc<dyn core::SerializedHttpExecutor>,
        auth_config: core::AuthClientConfig,
        binary_executor: JsValue,
        download_sink_executor: JsValue,
        upload_source_executor: JsValue,
        take_upload_source_binary: Function,
    ) -> Result<(Arc<core::Runtime>, WebAttachmentResources), JsValue> {
        let foreground_upload_transfer: Arc<dyn core::AttachmentUploadTransferPort> =
            Arc::new(JsForegroundUploadTransfer {
                executor: binary_executor.clone(),
            });
        let binary = Arc::new(JsBinaryTransferExecutor::new(binary_executor)?);
        let transfer: Arc<dyn core::AttachmentDownloadTransferPort> =
            Arc::new(JsAttachmentDownloadTransfer::new(Arc::clone(&binary))?);
        let download_sink_port: Arc<dyn core::AttachmentDownloadSinkPort> =
            Arc::new(JsAttachmentDownloadSinkPort::new(download_sink_executor)?);
        let upload_source_port: Arc<dyn core::AttachmentUploadSourcePort> = Arc::new(
            JsAttachmentUploadSourcePort::new(upload_source_executor, take_upload_source_binary)?,
        );
        let runtime = core::Runtime::with_configured_serialized_executors(
            replica,
            platform,
            http,
            auth_config,
        );
        runtime.install_teardown_host_cleanup(Arc::new(JsSpoolTeardown(Arc::clone(&binary))));
        runtime.install_attachment_download(core::AttachmentDownloadFacade::new(
            transfer,
            download_sink_port,
        ));
        runtime.install_attachment_upload(core::AttachmentUploadFacade::new(
            upload_source_port,
            foreground_upload_transfer,
        ));
        Ok((
            runtime,
            WebAttachmentResources {
                binary,
                closed: OnceFlag::new(),
            },
        ))
    }

    #[cfg(feature = "binding-test-harness")]
    use {
        std::{cell::RefCell, rc::Rc},
        tokio::sync::Notify,
        wasm_bindgen_futures::spawn_local,
        zeroize::Zeroize,
    };

    #[cfg(feature = "binding-test-harness")]
    #[wasm_bindgen::prelude::wasm_bindgen]
    pub struct WebAttachmentBridgeTestHarness {
        binary: Arc<JsBinaryTransferExecutor>,
        transfer: Arc<JsAttachmentDownloadTransfer>,
        foreground_transfer: Arc<JsForegroundUploadTransfer>,
        download: RefCell<Option<Box<dyn core::AttachmentDownloadBinary>>>,
        foreground_upload: RefCell<Option<Box<dyn core::AttachmentUploadBinary>>>,
        close_signal: Rc<Notify>,
    }

    #[cfg(feature = "binding-test-harness")]
    #[wasm_bindgen::prelude::wasm_bindgen]
    pub struct WebAttachmentUploadSourceBridgeTestHarness {
        port: Arc<JsAttachmentUploadSourcePort>,
        source: RefCell<Option<Box<dyn core::AttachmentUploadSource>>>,
    }

    #[cfg(feature = "binding-test-harness")]
    #[wasm_bindgen::prelude::wasm_bindgen]
    impl WebAttachmentUploadSourceBridgeTestHarness {
        #[wasm_bindgen::prelude::wasm_bindgen(constructor)]
        pub fn new(executor: JsValue, take_binary: Function) -> Result<Self, JsValue> {
            Ok(Self {
                port: Arc::new(JsAttachmentUploadSourcePort::new(executor, take_binary)?),
                source: RefCell::new(None),
            })
        }

        pub async fn claim(&self) -> Result<(), JsValue> {
            let source = core::AttachmentUploadSourcePort::claim(
                self.port.as_ref(),
                &core::AccountId::from("account-source"),
                "vault-source",
                "item-source",
                "held.txt",
                "text/plain",
                "capability-source",
                1,
            )
            .await
            .map_err(|error| JsValue::from_str(&format!("{error:?}")))?;
            *self.source.borrow_mut() = Some(source);
            Ok(())
        }

        pub async fn cancel_read(&self) -> Result<String, JsValue> {
            let mut source = self
                .source
                .borrow_mut()
                .take()
                .ok_or_else(|| JsValue::from_str("No Upload source is held"))?;
            let cancellation = core::RequestCancellation::new();
            cancellation.cancel();
            match core::AttachmentUploadSource::next_chunk(source.as_mut(), cancellation).await {
                Err(core::AttachmentUploadSourceError::Cancelled) => Ok("cancelled".into()),
                _ => Err(JsValue::from_str("Invariant")),
            }
        }

        pub async fn read_once(&self) -> Result<String, JsValue> {
            let mut source = self
                .source
                .borrow_mut()
                .take()
                .ok_or_else(|| JsValue::from_str("No Upload source is held"))?;
            match core::AttachmentUploadSource::next_chunk(
                source.as_mut(),
                core::RequestCancellation::new(),
            )
            .await
            {
                Ok(Some(mut bytes)) => {
                    let length = bytes.len();
                    bytes.zeroize();
                    Ok(format!("chunk:{length}"))
                }
                Ok(None) => Ok("end".into()),
                Err(error) => Err(JsValue::from_str(&format!("{error:?}"))),
            }
        }
    }

    #[cfg(feature = "binding-test-harness")]
    #[wasm_bindgen::prelude::wasm_bindgen]
    impl WebAttachmentBridgeTestHarness {
        #[wasm_bindgen::prelude::wasm_bindgen(constructor)]
        pub fn new(binary_executor: JsValue) -> Result<Self, JsValue> {
            let foreground_transfer = Arc::new(JsForegroundUploadTransfer {
                executor: binary_executor.clone(),
            });
            let binary = Arc::new(JsBinaryTransferExecutor::new(binary_executor)?);
            let transfer = Arc::new(JsAttachmentDownloadTransfer::new(Arc::clone(&binary))?);
            Ok(Self {
                binary,
                transfer,
                foreground_transfer,
                download: RefCell::new(None),
                foreground_upload: RefCell::new(None),
                close_signal: Rc::new(Notify::new()),
            })
        }

        pub fn parse_upload_source_answer(&self, json: String) -> Result<String, JsValue> {
            let answer = parse_source_answer(&json).map_err(|_| JsValue::from_str("Invariant"))?;
            Ok(match answer {
                SourceAnswer::Claimed => "claimed",
                SourceAnswer::Chunk => "chunk",
                SourceAnswer::End => "end",
                SourceAnswer::Closed => "closed",
                SourceAnswer::Retired => "retired",
                SourceAnswer::RetirementCompleted => "retirementCompleted",
                SourceAnswer::SourceFailure => "sourceFailure",
                SourceAnswer::Cancelled => "cancelled",
                SourceAnswer::InvariantViolation => "invariantViolation",
            }
            .into())
        }

        pub async fn open_download(&self, url: String) -> Result<(), JsValue> {
            let request = core::AttachmentDownloadBinaryRequest {
                download_url: url,
                headers: vec![("x-signed".into(), "opaque".into())],
                max_response_bytes: 1024,
                max_chunk_bytes: 256,
            };
            let download =
                core::AttachmentDownloadTransferPort::open(self.transfer.as_ref(), request)
                    .await
                    .map_err(|error| JsValue::from_str(&format!("{error:?}")))?;
            *self.download.borrow_mut() = Some(download);
            Ok(())
        }

        pub fn drop_download(&self) {
            self.download.borrow_mut().take();
        }

        pub async fn open_foreground_upload(&self) -> Result<(), JsValue> {
            let upload = core::AttachmentUploadTransferPort::open(
                self.foreground_transfer.as_ref(),
                &core::AccountId::from("account-foreground"),
                "attachment-foreground",
                "https://objects.test/foreground?opaque=credential",
                3,
                core::RequestCancellation::new(),
            )
            .await
            .map_err(|error| JsValue::from_str(&format!("{error:?}")))?;
            *self.foreground_upload.borrow_mut() = Some(upload);
            Ok(())
        }

        pub async fn abort_foreground_upload(&self) -> Result<(), JsValue> {
            let mut upload = self
                .foreground_upload
                .borrow_mut()
                .take()
                .ok_or_else(|| JsValue::from_str("No foreground Upload is held"))?;
            upload
                .abort()
                .await
                .map_err(|error| JsValue::from_str(&format!("{error:?}")))
        }

        pub async fn finish_foreground_upload(&self) -> Result<String, JsValue> {
            let mut upload = self
                .foreground_upload
                .borrow_mut()
                .take()
                .ok_or_else(|| JsValue::from_str("No foreground Upload is held"))?;
            let outcome = upload
                .finish(&"0".repeat(64), core::RequestCancellation::new())
                .await
                .map_err(|error| JsValue::from_str(&format!("{error:?}")))?;
            let answer = match &outcome {
                core::AttachmentUploadBinaryOutcome::Uploaded { ciphertext_sha256 } => {
                    format!("uploaded:{ciphertext_sha256}")
                }
                core::AttachmentUploadBinaryOutcome::NotDispatched => "notDispatched".into(),
                core::AttachmentUploadBinaryOutcome::Rejected { status } => {
                    format!("rejected:{status}")
                }
                core::AttachmentUploadBinaryOutcome::Ambiguous => "ambiguous".into(),
                core::AttachmentUploadBinaryOutcome::Cancelled => "cancelled".into(),
            };
            if !matches!(
                outcome,
                core::AttachmentUploadBinaryOutcome::Uploaded { .. }
            ) {
                upload
                    .abort()
                    .await
                    .map_err(|error| JsValue::from_str(&format!("{error:?}")))?;
            }
            Ok(answer)
        }

        pub async fn cancel_foreground_finish(&self) -> Result<String, JsValue> {
            let mut upload = self
                .foreground_upload
                .borrow_mut()
                .take()
                .ok_or_else(|| JsValue::from_str("No foreground Upload is held"))?;
            let cancellation = core::RequestCancellation::new();
            cancellation.cancel();
            let outcome = upload
                .finish(&"0".repeat(64), cancellation)
                .await
                .map_err(|error| JsValue::from_str(&format!("{error:?}")))?;
            if outcome != core::AttachmentUploadBinaryOutcome::Cancelled {
                return Err(JsValue::from_str("Invariant"));
            }
            Ok("cancelled".into())
        }

        pub async fn cancel_foreground_write(&self) -> Result<String, JsValue> {
            let mut upload = self
                .foreground_upload
                .borrow_mut()
                .take()
                .ok_or_else(|| JsValue::from_str("No foreground Upload is held"))?;
            let cancellation = core::RequestCancellation::new();
            cancellation.cancel();
            match core::AttachmentUploadBinary::write(upload.as_mut(), &[1], cancellation).await {
                Err(core::AttachmentTransferError::Transient) => Ok("cancelled".into()),
                _ => Err(JsValue::from_str("Invariant")),
            }
        }

        pub fn start_pending_download(&self, url: String, callback: Function) {
            let transfer = Arc::clone(&self.transfer);
            let close_signal = Rc::clone(&self.close_signal);
            spawn_local(async move {
                let request = core::AttachmentDownloadBinaryRequest {
                    download_url: url,
                    headers: Vec::new(),
                    max_response_bytes: 1024,
                    max_chunk_bytes: 256,
                };
                let open = core::AttachmentDownloadTransferPort::open(transfer.as_ref(), request);
                tokio::pin!(open);
                let result = tokio::select! {
                    _ = close_signal.notified() => "abandoned",
                    _ = &mut open => "completed",
                };
                let _ = callback.call1(&JsValue::UNDEFINED, &JsValue::from_str(result));
            });
        }

        pub fn close(&self) {
            self.close_signal.notify_waiters();
            self.download.borrow_mut().take();
            self.foreground_upload.borrow_mut().take();
            self.binary.close();
        }
    }

    #[cfg(feature = "binding-test-harness")]
    impl Drop for WebAttachmentBridgeTestHarness {
        fn drop(&mut self) {
            self.close();
        }
    }
}

#[cfg(all(target_arch = "wasm32", feature = "binding-test-harness"))]
pub use wasm::WebAttachmentBridgeTestHarness;
#[cfg(target_arch = "wasm32")]
pub(crate) use wasm::{configured_runtime, WebAttachmentResources};

#[cfg(test)]
mod tests {
    use super::{
        bridge_transfer_error, download_control_input, OnceFlag, TransferFailureClass, TransferIds,
    };
    use bittery_client_core::AttachmentTransferError;

    #[test]
    fn binary_transfer_failures_follow_the_runtime_retry_contract() {
        assert_eq!(
            bridge_transfer_error(TransferFailureClass::Transient),
            AttachmentTransferError::Transient
        );
        assert_eq!(
            bridge_transfer_error(TransferFailureClass::Cancelled),
            AttachmentTransferError::Transient
        );
        assert_eq!(
            bridge_transfer_error(TransferFailureClass::Invariant),
            AttachmentTransferError::Invariant
        );
    }

    #[test]
    fn transfer_ids_are_unique_and_do_not_embed_runtime_identity() {
        let ids = TransferIds::from_prefix([0xa5; 16]);
        let first = ids.next().unwrap();
        let second = ids.next().unwrap();

        assert_ne!(first, second);
        for identity in ["account-a", "operation-a", "attachment-a", "https://signed"] {
            assert!(!first.contains(identity));
            assert!(!second.contains(identity));
        }
    }

    #[test]
    fn both_download_passes_forward_only_the_invocation_capability_and_bounds() {
        let request = || bittery_client_core::AttachmentDownloadBinaryRequest {
            download_url: "https://objects.test/source?opaque=credential".into(),
            headers: vec![("x-signed".into(), "opaque-header".into())],
            max_response_bytes: 991,
            max_chunk_bytes: 73,
        };
        let ids = TransferIds::from_prefix([0x5a; 16]);
        let scan = download_control_input(ids.next().unwrap(), request());
        let transcrypt = download_control_input(ids.next().unwrap(), request());

        assert_ne!(scan.transfer_id, transcrypt.transfer_id);
        for pass in [scan, transcrypt] {
            assert_eq!(pass.url, "https://objects.test/source?opaque=credential");
            assert_eq!(pass.headers, [("x-signed".into(), "opaque-header".into())]);
            assert_eq!(pass.max_response_bytes, 991);
            assert_eq!(pass.max_chunk_bytes, 73);
        }
    }

    #[test]
    fn resources_are_released_once() {
        let released = OnceFlag::new();

        assert!(released.take());
        assert!(!released.take());
    }

    #[test]
    fn a_host_surface_has_exactly_the_expected_names() {
        let names = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
        assert!(super::exact_surface_names(names(&["b", "a"]), &["a", "b"]));
        assert!(!super::exact_surface_names(names(&["a", "b"]), &["a"]));
    }
}
