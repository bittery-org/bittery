//! The files of an Item: upload, download, rename and delete.
//!
//! These are online requests and no accepted work. Each runs in `Runtime::while_unlocked`, so nothing
//! of a file outlives the Session. The host gives the file along with the request, or takes it with
//! the answer.
use super::changes::AccountScope;
use super::foreground_server::ForegroundServerFlow;
use super::session::ended_meanwhile;
use super::vault_key::{sealing_key, unwrap_vault_key, SealingKey, VaultKeyMaterial};
use super::*;
use crate::{
    auth_http::{
        AttachmentDeleteAnswer, AttachmentDownloadGrant, AttachmentDownloadGrantAnswer,
        AttachmentMetadataCreateAnswer, AttachmentRenameAnswer, AttachmentUploadGrantAnswer,
        Failure,
    },
    device_timer::{upload_ms, within, REQUEST_MS},
    ports::{HostObject, HostPort},
    replica::{
        AuthorityAttachmentRecord, AuthorityItemRecord, AuthorityVaultRecord, AuthorityVaultRole,
    },
    server_contract::{
        AttachmentUploadBody, AttachmentUploadResponse, CreateAttachmentBody, UpdateAttachmentBody,
        VaultAttachmentResponse,
    },
};
use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use bittery_crypto_core::{
    attachment_blob::{
        AttachmentBlobDecryptor, AttachmentBlobEncryptor, AttachmentBlobScope,
        AttachmentEnvelopeScanner, MAX_ATTACHMENT_ENVELOPE_INPUT_CHUNK,
    },
    decrypt_with_aad, encrypt_with_aad, generate_encryption_key, AadContext, EncryptedData,
};
use std::collections::VecDeque;

/// What comes with a request besides its JSON. It is dropped with the request.
pub enum RequestFile {
    /// The file that the person chose.
    Source(Box<dyn FileSource>),
    /// Where the opened file goes.
    Target(Box<dyn FileTarget>),
}

#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
pub trait FileSource: HostObject {
    /// The next bytes, and none at the end of the file.
    async fn read(&mut self, max_bytes: usize) -> Result<Zeroizing<Vec<u8>>, RuntimeError>;
}

/// Without `finish`, nobody ever sees what was written, and dropping this deletes it.
#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
pub trait FileTarget: HostObject {
    async fn write(&mut self, bytes: &[u8]) -> Result<(), RuntimeError>;
    /// Everything is written. Whatever takes time before `finish` happens here.
    async fn complete(&mut self) -> Result<(), RuntimeError> {
        Ok(())
    }
    /// Part of handing over the answer, so it neither waits nor calls the Runtime.
    fn finish(self: Box<Self>) -> Result<(), RuntimeError>;
}

/// The encrypted content of files. The Server hands out the addresses, and whoever has one can use it,
/// so nobody stores or logs them.
#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
pub trait ObjectStorage: HostPort {
    async fn download(
        &self,
        url: &str,
        pin: Option<TlsPin>,
    ) -> Result<Box<dyn ObjectDownload>, TransferFailed>;
    async fn upload(
        &self,
        url: &str,
        pin: Option<TlsPin>,
    ) -> Result<Box<dyn ObjectUpload>, TransferFailed>;
}

/// Dropping it ends the download.
#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
pub trait ObjectDownload: HostObject {
    async fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, TransferFailed>;
}

/// Dropping it ends the upload and removes what the host kept for it.
#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
pub trait ObjectUpload: HostObject {
    async fn write(&mut self, bytes: &[u8]) -> Result<(), TransferFailed>;
    /// Fails only when the storage certainly does not have the content.
    async fn finish(&mut self) -> Result<ObjectUploadOutcome, TransferFailed>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectUploadOutcome {
    Uploaded,
    /// Without an answer the content may have arrived all the same.
    Unanswered,
}

/// Only a change of Server key calls for a different action than trying again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferFailed {
    Unavailable,
    ServerKeyMismatch,
}

impl TransferFailed {
    fn explain(self, message: &'static str) -> RuntimeError {
        match self {
            Self::Unavailable => retryable(message),
            Self::ServerKeyMismatch => RuntimeError::new(
                RuntimeErrorCode::ServerKeyMismatch,
                "the Server key does not match",
            ),
        }
    }
}

const UNREACHABLE: RuntimeErrorCode = RuntimeErrorCode::RetryableTransport;

pub(super) struct Upload {
    pub(super) import_shared: Option<bool>,
    pub(super) account_id: AccountId,
    pub(super) item_id: String,
    pub(super) name: String,
    pub(super) content_type: String,
    pub(super) file_size: u64,
    pub(super) vault_id: Option<String>,
}

impl Runtime {
    fn object_storage(&self) -> Result<Arc<dyn ObjectStorage>, RuntimeError> {
        let storage = self.object_storage.lock();
        let storage = storage.expect("object storage lock poisoned").clone();
        storage.ok_or_else(|| RuntimeError::invariant("this host has no storage for files"))
    }

    /// Reads the content twice: it is checked as a whole before the first byte of it is opened.
    pub(super) async fn download_attachment(
        &self,
        account_id: AccountId,
        attachment_id: String,
        file: &mut Option<RequestFile>,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let routes = self.access().account(&account_id).routes.clone();
        routes
            .during_transfer(self.download_file(account_id, attachment_id, file, cancellation))
            .await
    }

    async fn download_file(
        &self,
        account_id: AccountId,
        attachment_id: String,
        file: &mut Option<RequestFile>,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let Some(RequestFile::Target(target)) = file else {
            return Err(sink_missing());
        };
        let storage = self.object_storage()?;
        let flow =
            ForegroundServerFlow::open(self, &account_id, &cancellation, UNREACHABLE).await?;
        let (source, vault) = attachment_and_vault(&flow.expected, &attachment_id)?;
        let key = unwrap_vault_key(&vault, &flow.expected.user_id, &flow.session.keys)
            .map_err(|error| RuntimeError::invariant(&error.message))?;
        let key = open_attachment_key(&key, &source)?;
        let url = download_address(&flow, &source).await?;
        let file_size = u64::try_from(source.file_size)
            .map_err(|_| size_rejected("Attachment size authority is invalid"))?;
        let most = sealed_size(file_size)?;
        let mut checked = Arriving::open(&flow, &*storage, &url, most).await?;
        let mut scanner = AttachmentEnvelopeScanner::new();
        while let Some(content) = checked.next().await? {
            for chunk in content.chunks(MAX_ATTACHMENT_ENVELOPE_INPUT_CHUNK) {
                let pushed = scanner.push(chunk);
                pushed.map_err(|_| retryable("Attachment ciphertext is invalid"))?;
            }
        }
        drop(checked);
        let scan = scanner.finish();
        let scan = scan.map_err(|_| retryable("Attachment ciphertext is invalid"))?;
        let scope = AttachmentBlobScope::new(
            source.blob_vault_id.clone(),
            source.id.clone(),
            source.uploaded_by.clone(),
        );
        let mut decryptor = AttachmentBlobDecryptor::new(scan, *key, scope)
            .map_err(|_| RuntimeError::invariant("Attachment decryptor could not be created"))?;
        let mut opened = OpenedFile {
            target: &mut **target,
            bytes: 0,
            expected: file_size,
        };
        let not_authentic = |_| retryable("Attachment ciphertext authentication failed");
        // On a slow line the first address is over by now.
        let url = download_address(&flow, &source).await?;
        let mut sealed = Arriving::open(&flow, &*storage, &url, most).await?;
        while let Some(content) = sealed.next().await? {
            for chunk in content.chunks(MAX_ATTACHMENT_ENVELOPE_INPUT_CHUNK) {
                let plaintext = decryptor.push(chunk).map_err(not_authentic)?;
                opened.write(Zeroizing::new(plaintext)).await?;
            }
        }
        decryptor.finish().map_err(not_authentic)?;
        if opened.bytes != opened.expected {
            return Err(retryable(
                "Attachment plaintext length is not authoritative",
            ));
        }
        target.complete().await?;
        Ok(RuntimeResponse::AttachmentDownloaded {
            account_id,
            attachment_id,
        })
    }

    pub(super) async fn upload_attachment(
        &self,
        upload: Upload,
        file: &mut Option<RequestFile>,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let routes = self.access().account(&upload.account_id).routes.clone();
        routes
            .during_transfer(self.upload_file(upload, file, cancellation))
            .await
    }

    async fn upload_file(
        &self,
        upload: Upload,
        file: &mut Option<RequestFile>,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let sealed_bytes = upload.validate()?;
        let Some(RequestFile::Source(source)) = file else {
            return Err(RuntimeError::new(
                RuntimeErrorCode::SourceFailure,
                "an upload needs its file",
            ));
        };
        let storage = self.object_storage()?;
        let (account_id, item_id) = (&upload.account_id, &upload.item_id);
        let of_the_item = |change: &OperationRecord| change.changes_item(item_id);
        let flow = ForegroundServerFlow::open_after(
            self,
            account_id,
            of_the_item,
            &cancellation,
            UNREACHABLE,
        )
        .await?;
        let mut target = UploadTarget::of(&flow, &upload)?;
        let file_size = i32::try_from(upload.file_size)
            .map_err(|_| size_rejected("Attachment plaintext is too large"))?;
        let mut is_refreshed = false;
        let grant = loop {
            let body = AttachmentUploadBody {
                vault_id: target.vault.id.clone(),
                vault_key_version: target.vault.key_version,
                content_type: "application/octet-stream".into(),
                file_size,
            };
            let answer = flow.answered(|token| {
                let (http, body, cancelled) = (&flow.http, &body, cancellation.clone());
                async move {
                    http.create_attachment_upload_grant(&token, item_id, body, cancelled)
                        .await
                }
            });
            match answer.await {
                Err(error) if is_outdated(&error) && !is_refreshed => {
                    is_refreshed = true;
                    target = target.under_the_current_key(&flow, &upload).await?;
                }
                answer => break answer?,
            }
        };
        let grant = match grant {
            Some(AttachmentUploadGrantAnswer::Grant(grant)) => grant,
            Some(AttachmentUploadGrantAnswer::AccessDenied) => {
                return Err(denied("Attachment Upload was denied"));
            }
            Some(AttachmentUploadGrantAnswer::SizeRejected) => {
                return Err(size_rejected("Attachment size was rejected"));
            }
            Some(AttachmentUploadGrantAnswer::Unavailable) if upload.import_shared.is_some() => {
                return Err(RuntimeError::new(
                    RuntimeErrorCode::NotApplied,
                    "the Server did not grant a file upload",
                ));
            }
            Some(
                AttachmentUploadGrantAnswer::Conflict | AttachmentUploadGrantAnswer::Unavailable,
            )
            | None => {
                return Err(retryable("Attachment Upload grant failed"));
            }
        };
        if grant.attachment_id.is_empty() || grant.key.is_empty() || grant.upload_url.is_empty() {
            return Err(RuntimeError::invariant(
                "Attachment Upload grant is malformed",
            ));
        }

        let user_id = &flow.expected.user_id;
        let scope = AttachmentBlobScope::new(
            target.vault.id.clone(),
            grant.attachment_id.clone(),
            user_id.clone(),
        );
        let mut encryptor =
            AttachmentBlobEncryptor::new(*target.attachment_key, scope).map_err(|_| {
                RuntimeError::invariant("Attachment blob encryptor could not be created")
            })?;
        let failed = |error: TransferFailed| error.explain("Attachment binary upload failed");
        let address = flow.http.file_address(grant.upload_url.clone());
        let sending = storage
            .upload(&address, flow.http.pin_for_file(&address))
            .await;
        let mut sending = sending.map_err(failed)?;
        let mut read_bytes = 0_u64;
        loop {
            let chunk = source.read(MAX_ATTACHMENT_ENVELOPE_INPUT_CHUNK).await?;
            read_bytes = read_bytes.saturating_add(chunk.len() as u64);
            if chunk.len() > MAX_ATTACHMENT_ENVELOPE_INPUT_CHUNK || read_bytes > upload.file_size {
                return Err(size_rejected("Attachment source exceeds its declared size"));
            }
            if chunk.is_empty() {
                break;
            }
            let encrypted = encryptor
                .push(&chunk)
                .map_err(|_| RuntimeError::invariant("Attachment blob encryption failed"))?;
            if !encrypted.is_empty() {
                sending.write(&encrypted).await.map_err(failed)?;
            }
        }
        if read_bytes != upload.file_size {
            return Err(size_rejected(
                "Attachment source length does not match its declaration",
            ));
        }
        let finish = encryptor
            .finish()
            .map_err(|_| RuntimeError::invariant("Attachment blob encryption failed"))?;
        if finish.byte_length != sealed_bytes || finish.plaintext_length != upload.file_size {
            return Err(RuntimeError::invariant(
                "Attachment encrypted size is inconsistent",
            ));
        }
        sending.write(&finish.final_chunk).await.map_err(failed)?;
        let finished = within(
            self.http_transport.timer(),
            upload_ms(sealed_bytes),
            sending.finish(),
        );
        let finished = finished.await;
        let is_uncertain = match finished.unwrap_or(Ok(ObjectUploadOutcome::Unanswered)) {
            Ok(outcome) => outcome == ObjectUploadOutcome::Unanswered,
            Err(error) => return Err(failed(error)),
        };
        drop(sending);

        let (created, body) = loop {
            let body = target.seal(&grant, &upload, user_id)?;
            let answer = flow.answered(|token| {
                let (http, body, cancelled) = (&flow.http, &body, cancellation.clone());
                async move {
                    http.create_attachment_metadata(&token, item_id, body, cancelled)
                        .await
                }
            });
            match answer.await {
                // The file is uploaded, and only its key is wrapped for the Vault.
                Err(error) if is_outdated(&error) && !is_refreshed => {
                    is_refreshed = true;
                    target = target.under_the_current_key(&flow, &upload).await?;
                }
                answer => break (answer?, body),
            }
        };
        let is_created = matches!(created, Some(AttachmentMetadataCreateAnswer::Created(_)));
        match created {
            Some(AttachmentMetadataCreateAnswer::Created(created))
                if created.attachment_id != grant.attachment_id =>
            {
                return Err(RuntimeError::invariant(
                    "Attachment metadata returned a foreign identity",
                ));
            }
            Some(AttachmentMetadataCreateAnswer::AccessDenied) => {
                return Err(denied("Attachment metadata creation was denied"));
            }
            Some(AttachmentMetadataCreateAnswer::Missing) => {
                return Err(missing("Item authority is missing"));
            }
            Some(AttachmentMetadataCreateAnswer::Rejected) if !is_uncertain => {
                return Err(retryable("Attachment metadata was rejected"));
            }
            _ => {}
        }
        let is_there = |item: &AuthorityItemRecord| {
            let mut files = item.attachments.iter();
            item.vault_id == target.vault.id
                && files.any(|file| is_registered(file, &body, item_id, user_id))
        };
        let stored = self.store_changed_item(&flow, &target.vault, item_id, is_there);
        let replica_revision = match stored.await {
            // The Server has confirmed the file, and its event brings it here.
            Err(error) if is_created && error.code == RuntimeErrorCode::RetryableTransport => {
                self.require_snapshot(account_id)?.revision
            }
            stored => stored?,
        };
        Ok(RuntimeResponse::AttachmentUploaded {
            attachment_id: grant.attachment_id,
            replica_revision,
        })
    }

    pub(super) async fn delete_attachment(
        &self,
        account_id: AccountId,
        (attachment_id, vault_id): (String, Option<String>),
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let state = self.require_snapshot(&account_id)?;
        let item_id = attachment_and_vault(&state, &attachment_id)?.0.item_id;
        let of_the_item = |change: &OperationRecord| change.changes_item(&item_id);
        let flow = ForegroundServerFlow::open_after(
            self,
            &account_id,
            of_the_item,
            &cancellation,
            UNREACHABLE,
        )
        .await?;
        let (file, vault) = changeable_attachment(&flow.expected, &attachment_id)?;
        require_place(&vault, vault_id.as_deref())?;
        let answer = flow.answered(|token| {
            let (http, id, cancelled) = (&flow.http, &attachment_id, cancellation.clone());
            async move { http.delete_attachment(&token, id, cancelled).await }
        });
        if let Some(AttachmentDeleteAnswer::AccessDenied) = answer.await? {
            return Err(denied("Attachment Delete was denied"));
        }
        let is_gone = |item: &AuthorityItemRecord| {
            let mut files = item.attachments.iter();
            item.vault_id == file.vault_id && files.all(|file| file.id != attachment_id)
        };
        self.store_changed_item(&flow, &vault, &file.item_id, is_gone)
            .await?;
        Ok(RuntimeResponse::AttachmentDeleted {
            account_id,
            attachment_id,
        })
    }

    pub(super) async fn rename_attachment(
        &self,
        account_id: AccountId,
        (attachment_id, vault_id): (String, Option<String>),
        name: String,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        validate_name(&name)?;
        let state = self.require_snapshot(&account_id)?;
        let item_id = attachment_and_vault(&state, &attachment_id)?.0.item_id;
        let _item = self
            .item_changes
            .lock(&(account_id.clone(), item_id.clone()))
            .await;
        let of_the_item = |change: &OperationRecord| change.changes_item(&item_id);
        let flow = ForegroundServerFlow::open_after(
            self,
            &account_id,
            of_the_item,
            &cancellation,
            UNREACHABLE,
        )
        .await?;
        let keys = &flow.session.keys;
        let (mut file, mut vault) = changeable_attachment(&flow.expected, &attachment_id)?;
        require_place(&vault, vault_id.as_deref())?;
        let mut body = encrypt_attachment_name(keys, &flow.expected, &file, &vault, &name)?;
        let mut is_refreshed = false;
        let answer = loop {
            let answer = flow.answered(|token| {
                let (http, id) = (&flow.http, &attachment_id);
                let (body, cancelled) = (&body, cancellation.clone());
                async move { http.rename_attachment(&token, id, body, cancelled).await }
            });
            match answer.await {
                Err(error) if is_outdated(&error) && !is_refreshed => {
                    is_refreshed = true;
                    self.refresh_vault_keys(&account_id, &cancellation).await?;
                    let state = self.require_snapshot(&account_id)?;
                    let known_vault = vault.id;
                    (file, vault) = attachment_and_vault(&state, &attachment_id)?;
                    if vault.id != known_vault {
                        return Err(retryable("the Item was moved before the Rename"));
                    }
                    body = encrypt_attachment_name(keys, &state, &file, &vault, &name)?;
                }
                answer => break answer?,
            }
        };
        match answer {
            Some(AttachmentRenameAnswer::Missing) => {
                return Err(missing("Attachment authority is missing"));
            }
            Some(AttachmentRenameAnswer::AccessDenied) => {
                return Err(denied("Attachment Rename was denied"));
            }
            Some(AttachmentRenameAnswer::Updated | AttachmentRenameAnswer::Ambiguous) | None => {}
        }
        let is_renamed = |item: &AuthorityItemRecord| {
            item.attachments.iter().any(|current| {
                current.id == attachment_id
                    && current.encrypted_name == body.encrypted_name
                    && current.encryption_iv == body.encryption_iv
                    && current.encryption_algorithm == body.encryption_algorithm
                    && has_the_same_key(&file, current)
            })
        };
        self.store_changed_item(&flow, &vault, &item_id, is_renamed)
            .await?;
        Ok(RuntimeResponse::AttachmentRenamed {
            account_id,
            attachment_id,
        })
    }

    /// Reads the Item after a file command and stores it. The Server did what was asked for if
    /// `is_done` says so.
    ///
    /// The worker may store something newer while the answer is on its way, so the answer only counts if
    /// the Item is still what it was before. Under another Vault key the Item has to be fetched again, and
    /// one that is gone by now does not come back.
    async fn store_changed_item(
        &self,
        flow: &ForegroundServerFlow<'_>,
        vault: &AuthorityVaultRecord,
        item_id: &str,
        is_done: impl Fn(&AuthorityItemRecord) -> bool,
    ) -> Result<u64, RuntimeError> {
        let account_id = &flow.expected.account_id;
        let mut was_done = false;
        loop {
            let before = self.require_snapshot(account_id)?;
            let item = fetch_item(flow, item_id).await?;
            // Somebody may have changed it again since the first look.
            was_done = was_done || is_done(&item);
            if !was_done {
                return Err(retryable("the Server does not show what was asked for"));
            }
            let is_stored = self
                .change_account(&AccountScope::from(&flow.expected), |state| {
                    let stored = state.item(item_id);
                    if stored.is_some() && stored != before.item(item_id) {
                        return Ok(false);
                    }
                    let current = state.vault(&item.vault_id);
                    if stored.is_none() {
                        // It does not come back.
                    } else if current.is_some_and(|it| it.key_version == vault.key_version) {
                        state.put_item(item.clone());
                        if state.item(item_id) != before.item(item_id) {
                            state.unread.insert(item_id.to_owned());
                        }
                    } else {
                        state.needs_refresh = true;
                    }
                    Ok(true)
                })
                .await?;
            if is_stored {
                return Ok(self.require_snapshot(account_id)?.revision);
            }
        }
    }
}

/// Where the content of a file is, for a few minutes.
async fn download_address(
    flow: &ForegroundServerFlow<'_>,
    source: &AuthorityAttachmentRecord,
) -> Result<String, RuntimeError> {
    let grant = flow.answered(|token| {
        let (http, cancelled) = (&flow.http, flow.cancellation.clone());
        async move {
            http.create_attachment_download_grant(&token, &source.id, cancelled)
                .await
        }
    });
    let grant = grant.await?;
    let grant = grant.ok_or_else(|| retryable("Attachment download grant failed"))?;
    Ok(flow
        .http
        .file_address(validate_download_grant(grant, source)?.download_url))
}

/// The encrypted content of a download. It is never longer than its file can be.
struct Arriving<'a> {
    runtime: &'a Runtime,
    download: Box<dyn ObjectDownload>,
    most: u64,
}

impl<'a> Arriving<'a> {
    async fn open(
        flow: &ForegroundServerFlow<'a>,
        storage: &dyn ObjectStorage,
        url: &str,
        most: u64,
    ) -> Result<Self, RuntimeError> {
        let runtime = flow.runtime;
        let download = in_time(runtime, storage.download(url, flow.http.pin_for_file(url))).await?;
        Ok(Self {
            runtime,
            download,
            most,
        })
    }

    async fn next(&mut self) -> Result<Option<Vec<u8>>, RuntimeError> {
        let content = in_time(self.runtime, self.download.next_chunk()).await?;
        let length = content.as_ref().map_or(0, Vec::len) as u64;
        let too_long = || retryable("Attachment ciphertext is too long");
        self.most = self.most.checked_sub(length).ok_or_else(too_long)?;
        Ok(content)
    }
}

/// A line that brings nothing for this long is dead.
async fn in_time<T>(
    runtime: &Runtime,
    part: impl std::future::Future<Output = Result<T, TransferFailed>>,
) -> Result<T, RuntimeError> {
    within(runtime.http_transport.timer(), REQUEST_MS, part)
        .await
        .unwrap_or(Err(TransferFailed::Unavailable))
        .map_err(|error| error.explain("Attachment binary download failed"))
}

/// The plaintext of a download on its way to the host. It never gets longer than the Server said.
struct OpenedFile<'a> {
    target: &'a mut dyn FileTarget,
    bytes: u64,
    expected: u64,
}

impl OpenedFile<'_> {
    async fn write(&mut self, plaintext: Zeroizing<Vec<u8>>) -> Result<(), RuntimeError> {
        self.bytes = self.bytes.saturating_add(plaintext.len() as u64);
        if self.bytes > self.expected {
            return Err(size_rejected("Attachment plaintext exceeds its authority"));
        }
        if !plaintext.is_empty() {
            self.target.write(&plaintext).await?;
        }
        Ok(())
    }
}

/// The Vault of an upload, and the keys that its file gets.
struct UploadTarget {
    vault: AuthorityVaultRecord,
    vault_key: SealingKey,
    attachment_key: Zeroizing<[u8; 32]>,
}

impl UploadTarget {
    fn of(flow: &ForegroundServerFlow<'_>, upload: &Upload) -> Result<Self, RuntimeError> {
        let state = flow.runtime.require_snapshot(&upload.account_id)?;
        let (_, vault) = item_and_vault(&state, &upload.item_id)?;
        require_place(&vault, upload.vault_id.as_deref())?;
        if upload.import_shared == Some(false)
            && vault.vault_type == crate::replica::AuthorityVaultType::Team
        {
            return Err(RuntimeError::invariant("the import target is now shared"));
        }
        require_changeable(&state, &upload.item_id, &vault)?;
        Ok(Self {
            vault_key: sealing_key(&state, &vault, &flow.session.keys)?,
            attachment_key: Zeroizing::new(generate_encryption_key()),
            vault,
        })
    }

    /// After the Server refused the Vault key. The key of the file stays.
    async fn under_the_current_key(
        self,
        flow: &ForegroundServerFlow<'_>,
        upload: &Upload,
    ) -> Result<Self, RuntimeError> {
        flow.runtime
            .refresh_vault_keys(&upload.account_id, flow.cancellation)
            .await?;
        let current = Self::of(flow, upload)?;
        if current.vault.id != self.vault.id {
            return Err(retryable("the Item was moved during the Upload"));
        }
        Ok(Self {
            attachment_key: self.attachment_key,
            ..current
        })
    }

    fn seal(
        &self,
        grant: &AttachmentUploadResponse,
        upload: &Upload,
        user_id: &str,
    ) -> Result<CreateAttachmentBody, RuntimeError> {
        let seal = |plaintext: &str, key: &[u8], kind: &str| {
            let scope = AadContext {
                vault_id: self.vault.id.clone(),
                entity_id: grant.attachment_id.clone(),
                entity_type: kind.into(),
                version: 1,
                user_id: user_id.to_owned(),
            };
            encrypt_with_aad(plaintext, key, &scope)
                .map_err(|_| RuntimeError::invariant("Attachment metadata could not be sealed"))
        };
        let file_key = self.attachment_key.as_slice();
        let encoded_key = Zeroizing::new(BASE64.encode(file_key));
        let key = seal(&encoded_key, &self.vault_key, "attachment_key")?;
        let name = seal(&upload.name, file_key, "attachment_name")?;
        let content_type = seal(&upload.content_type, file_key, "attachment_content_type")?;
        Ok(CreateAttachmentBody {
            vault_id: self.vault.id.clone(),
            vault_key_version: self.vault.key_version,
            attachment_id: grant.attachment_id.clone(),
            storage_key: grant.key.clone(),
            encrypted_attachment_key: key.ciphertext,
            attachment_key_iv: key.iv,
            attachment_key_algorithm: key.algorithm,
            envelope_version: 1,
            encrypted_name: name.ciphertext,
            encrypted_content_type: content_type.ciphertext,
            encryption_iv: name.iv,
            encrypted_content_type_iv: content_type.iv,
            encryption_algorithm: name.algorithm,
            file_size: i32::try_from(upload.file_size)
                .map_err(|_| size_rejected("Attachment plaintext is too large"))?,
        })
    }
}

impl Upload {
    /// Answers how many bytes the Server will store.
    fn validate(&self) -> Result<u64, RuntimeError> {
        validate_name(&self.name)?;
        if self.content_type.trim().is_empty() || self.content_type.len() > 255 {
            return Err(size_rejected("Attachment content type is invalid"));
        }
        // The Server counts the encrypted size in the same way, so nobody has to ask it first.
        if self.file_size > AttachmentUploadBody::MAX_FILE_SIZE as u64 {
            return Err(RuntimeError::new(
                RuntimeErrorCode::FileTooLarge,
                "a file can have 100 MB at most",
            ));
        }
        if self.file_size == 0 {
            return Err(size_rejected("Attachment size is invalid"));
        }
        sealed_size(self.file_size)
    }
}

/// How long the envelope of a file of this size is: Base64 of the sealed Base64 of its content, with the tag of
/// 16 bytes in between, and 70 characters around it.
fn sealed_size(file_size: u64) -> Result<u64, RuntimeError> {
    let base64 = |length: u64| length.div_ceil(3).checked_mul(4);
    base64(file_size)
        .and_then(|content| base64(content.checked_add(16)?))
        .and_then(|content| content.checked_add(70))
        .ok_or_else(|| size_rejected("Attachment is too large"))
}

pub(super) fn item_and_vault(
    state: &AccountState,
    item_id: &str,
) -> Result<(AuthorityItemRecord, AuthorityVaultRecord), RuntimeError> {
    let item = state.item(item_id).ok_or_else(|| {
        RuntimeError::new(
            RuntimeErrorCode::AuthorityMissing,
            "Item authority is missing",
        )
    })?;
    let vault = state
        .vault(&item.vault_id)
        .ok_or_else(|| RuntimeError::invariant("Item Vault authority is missing"))?;
    Ok((item.clone(), vault.clone()))
}

fn changeable_attachment(
    state: &AccountState,
    attachment_id: &str,
) -> Result<(AuthorityAttachmentRecord, AuthorityVaultRecord), RuntimeError> {
    let (file, vault) = attachment_and_vault(state, attachment_id)?;
    require_changeable(state, &file.item_id, &vault)?;
    Ok((file, vault))
}

/// The Item was to be moved first, and the Server may have refused that.
fn require_place(vault: &AuthorityVaultRecord, wanted: Option<&str>) -> Result<(), RuntimeError> {
    match wanted {
        Some(wanted) if wanted != vault.id => Err(missing("the Item is in another Vault")),
        _ => Ok(()),
    }
}

fn require_changeable(
    state: &AccountState,
    item_id: &str,
    vault: &AuthorityVaultRecord,
) -> Result<(), RuntimeError> {
    state.require_vault_accepting_work(&vault.id)?;
    if state.waiting_change_of(item_id).is_some() {
        return Err(retryable("a change of the Item still waits to be sent"));
    }
    if vault.role == AuthorityVaultRole::ReadOnly {
        return Err(RuntimeError::new(
            RuntimeErrorCode::ReadOnly,
            "the Item belongs to a read-only Vault",
        ));
    }
    Ok(())
}

/// The Item with its files as the Server has them now. A command counts once they show it.
async fn fetch_item(
    flow: &ForegroundServerFlow<'_>,
    item_id: &str,
) -> Result<AuthorityItemRecord, RuntimeError> {
    let mut token = flow.token().await?;
    let item = loop {
        let cancelled = flow.cancellation.clone();
        match flow.http.fetch_item(&token, item_id, cancelled).await {
            Err(Failure::Refused { status: 401, .. }) => {
                token = flow.newer_token(&token, None).await?;
            }
            Err(Failure::Cancelled) => return Err(ended_meanwhile()),
            Err(_) => return Err(retryable("Item authority could not be confirmed")),
            Ok(item) => break item.ok_or_else(|| missing("Item authority is missing"))?,
        }
    };
    let files = flow.answered(|token| {
        let (http, cancelled) = (&flow.http, flow.cancellation.clone());
        async move {
            http.fetch_attachment_authority(&token, item_id, cancelled)
                .await
        }
    });
    let files = match files.await {
        Err(error) if error.code == RuntimeErrorCode::AuthenticationUnavailable => {
            return Err(RuntimeError::invariant(
                "Attachment authority response violated the protocol",
            ));
        }
        files => files?,
    };
    let files = files.ok_or_else(|| retryable("Attachment authority could not be fetched"))?;
    if item.id != item_id {
        return Err(RuntimeError::invariant(
            "Item authority returned a foreign identity",
        ));
    }
    if files
        .iter()
        .any(|file| file.item_id != item.id || file.vault_id != item.vault_id)
    {
        return Err(retryable("the Item was moved while its files were read"));
    }
    let files = files.into_iter().map(authority_attachment_from_dto);
    // This answer does not say since when the Item is in its Vault, and only a Move changes that.
    let known = flow.expected.item(item_id);
    let known = known.filter(|known| known.vault_id == item.vault_id);
    let in_vault_since = known.map_or(&item.updated_at, |known| &known.in_vault_since);
    Ok(AuthorityItemRecord {
        in_vault_since: in_vault_since.clone(),
        id: item.id,
        vault_id: item.vault_id,
        category: item.category.into(),
        favorite: item.favorite,
        encrypted_data: item.encrypted_data,
        encryption_iv: item.encryption_iv,
        encryption_algorithm: item.encryption_algorithm,
        version: item.version,
        encryption_version: item.encryption_version,
        encrypted_by_user_id: item.encrypted_by_user_id,
        last_modified_by: item.last_modified_by,
        created_at: item.created_at,
        updated_at: item.updated_at,
        deleted_at: item.deleted_at,
        attachments: files.collect(),
    })
}

fn is_registered(
    attachment: &AuthorityAttachmentRecord,
    body: &CreateAttachmentBody,
    item_id: &str,
    uploaded_by: &str,
) -> bool {
    attachment.id == body.attachment_id
        && attachment.item_id == item_id
        && attachment.vault_id == body.vault_id
        && attachment.storage_key == body.storage_key
        && attachment.encrypted_attachment_key == body.encrypted_attachment_key
        && attachment.attachment_key_iv == body.attachment_key_iv
        && attachment.attachment_key_algorithm == body.attachment_key_algorithm
        && attachment.envelope_version == body.envelope_version
        && attachment.encrypted_name == body.encrypted_name
        && attachment.encrypted_content_type == body.encrypted_content_type
        && attachment.encryption_iv == body.encryption_iv
        && attachment.encrypted_content_type_iv == body.encrypted_content_type_iv
        && attachment.encryption_algorithm == body.encryption_algorithm
        && attachment.file_size == body.file_size
        && attachment.uploaded_by == uploaded_by
}

fn attachment_and_vault(
    state: &AccountState,
    attachment_id: &str,
) -> Result<(AuthorityAttachmentRecord, AuthorityVaultRecord), RuntimeError> {
    let attachment = state
        .items
        .values()
        .flat_map(|item| &item.attachments)
        .find(|attachment| attachment.id == attachment_id)
        .ok_or_else(|| {
            RuntimeError::new(RuntimeErrorCode::AuthorityMissing, "Attachment missing")
        })?;
    let vault = state
        .vault(&attachment.vault_id)
        .ok_or_else(|| RuntimeError::invariant("Attachment Vault authority is missing"))?;
    Ok((attachment.clone(), vault.clone()))
}

fn encrypt_attachment_name(
    keys: &VaultKeyMaterial,
    state: &AccountState,
    attachment: &AuthorityAttachmentRecord,
    vault: &AuthorityVaultRecord,
    name: &str,
) -> Result<UpdateAttachmentBody, RuntimeError> {
    let vault_key = sealing_key(state, vault, keys)?;
    let attachment_key = open_attachment_key(&vault_key, attachment)?;
    let encrypted = encrypt_with_aad(
        name,
        &attachment_key[..],
        &attachment_scope(attachment, "attachment_name", 1),
    )
    .map_err(|_| RuntimeError::invariant("Attachment name could not be encrypted"))?;
    Ok(UpdateAttachmentBody {
        vault_id: attachment.vault_id.clone(),
        vault_key_version: vault.key_version,
        encrypted_name: encrypted.ciphertext,
        encryption_iv: encrypted.iv,
        encryption_algorithm: encrypted.algorithm,
    })
}

pub(super) fn attachment_scope(
    attachment: &AuthorityAttachmentRecord,
    entity_type: &str,
    version: u64,
) -> AadContext {
    AadContext {
        vault_id: attachment.vault_id.clone(),
        entity_id: attachment.id.clone(),
        entity_type: entity_type.into(),
        version,
        user_id: attachment.uploaded_by.clone(),
    }
}

pub(super) fn open_attachment_key(
    vault_key: &[u8],
    attachment: &AuthorityAttachmentRecord,
) -> Result<Zeroizing<[u8; 32]>, RuntimeError> {
    let encoded_key = decrypt_with_aad(
        &EncryptedData {
            ciphertext: attachment.encrypted_attachment_key.clone(),
            iv: attachment.attachment_key_iv.clone(),
            algorithm: attachment.attachment_key_algorithm.clone(),
        },
        vault_key,
        &attachment_scope(
            attachment,
            "attachment_key",
            attachment.envelope_version as u64,
        ),
    )
    .map(Zeroizing::new)
    .map_err(|_| RuntimeError::invariant("Attachment key could not be opened"))?;
    let decoded = Zeroizing::new(
        BASE64
            .decode(encoded_key.as_bytes())
            .map_err(|_| RuntimeError::invariant("Attachment key is malformed"))?,
    );
    if decoded.len() != 32 {
        return Err(RuntimeError::invariant(
            "Attachment key has an invalid length",
        ));
    }
    let mut key = Zeroizing::new([0_u8; 32]);
    key.copy_from_slice(&decoded);
    Ok(key)
}

/// The same file after a Move of its Item: key, name and content type are encrypted for the target
/// Vault. The stored content is not touched and keeps the Vault of its upload.
pub(super) fn reseal_attachment(
    source: &AuthorityAttachmentRecord,
    source_vault_key: &[u8],
    target_vault_id: &str,
    target_vault_key: &[u8],
) -> Result<AuthorityAttachmentRecord, RuntimeError> {
    let attachment_key = open_attachment_key(source_vault_key, source)?;
    let mut moved = source.clone();
    moved.vault_id = target_vault_id.to_owned();
    moved.envelope_version = source
        .envelope_version
        .checked_add(1)
        .ok_or_else(|| RuntimeError::invariant("Attachment envelope version overflowed"))?;
    let reseal = |ciphertext: &str, iv: &str, entity_type: &str| {
        let plaintext = Zeroizing::new(
            decrypt_with_aad(
                &EncryptedData {
                    ciphertext: ciphertext.to_owned(),
                    iv: iv.to_owned(),
                    algorithm: source.encryption_algorithm.clone(),
                },
                &attachment_key[..],
                &attachment_scope(source, entity_type, 1),
            )
            .map_err(|_| RuntimeError::invariant("Attachment metadata could not be opened"))?,
        );
        encrypt_with_aad(
            &plaintext,
            &attachment_key[..],
            &attachment_scope(&moved, entity_type, 1),
        )
        .map_err(|_| RuntimeError::invariant("Attachment metadata could not be encrypted"))
    };
    let name = reseal(
        &source.encrypted_name,
        &source.encryption_iv,
        "attachment_name",
    )?;
    let content_type = reseal(
        &source.encrypted_content_type,
        &source.encrypted_content_type_iv,
        "attachment_content_type",
    )?;
    let key = encrypt_with_aad(
        &Zeroizing::new(BASE64.encode(*attachment_key)),
        target_vault_key,
        &attachment_scope(&moved, "attachment_key", moved.envelope_version as u64),
    )
    .map_err(|_| RuntimeError::invariant("Attachment key could not be wrapped"))?;
    moved.encrypted_name = name.ciphertext;
    moved.encryption_iv = name.iv;
    moved.encryption_algorithm = name.algorithm;
    moved.encrypted_content_type = content_type.ciphertext;
    moved.encrypted_content_type_iv = content_type.iv;
    moved.encrypted_attachment_key = key.ciphertext;
    moved.attachment_key_iv = key.iv;
    moved.attachment_key_algorithm = key.algorithm;
    Ok(moved)
}

fn validate_download_grant(
    answer: AttachmentDownloadGrantAnswer,
    source: &AuthorityAttachmentRecord,
) -> Result<AttachmentDownloadGrant, RuntimeError> {
    let grant = match answer {
        AttachmentDownloadGrantAnswer::Grant(grant) => *grant,
        AttachmentDownloadGrantAnswer::StaleAuthority => {
            return Err(RuntimeError::new(
                RuntimeErrorCode::AuthorityMissing,
                "Attachment authority is missing",
            ));
        }
        AttachmentDownloadGrantAnswer::AccessDenied => {
            return Err(RuntimeError::new(
                RuntimeErrorCode::AccessDenied,
                "Attachment Download was denied",
            ));
        }
    };
    if grant.attachment_id != source.id
        || grant.item_id != source.item_id
        || grant.vault_id != source.vault_id
        || grant.blob_vault_id != source.blob_vault_id
        || grant.storage_key != source.storage_key
        || grant.envelope_version != source.envelope_version
        || grant.uploaded_by != source.uploaded_by
        || grant.encrypted_name != source.encrypted_name
        || grant.encrypted_content_type != source.encrypted_content_type
        || grant.encryption_iv != source.encryption_iv
        || grant.encrypted_content_type_iv != source.encrypted_content_type_iv
        || grant.encryption_algorithm != source.encryption_algorithm
        || grant.file_size != source.file_size
    {
        return Err(retryable("Attachment download grant authority is stale"));
    }
    let url = url::Url::parse(&grant.download_url)
        .map_err(|_| RuntimeError::invariant("Attachment download grant URL is invalid"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(RuntimeError::invariant(
            "Attachment download grant URL is invalid",
        ));
    }
    Ok(grant)
}

pub(super) fn authority_attachment_from_dto(
    attachment: VaultAttachmentResponse,
) -> AuthorityAttachmentRecord {
    AuthorityAttachmentRecord {
        id: attachment.id,
        item_id: attachment.item_id,
        vault_id: attachment.vault_id,
        blob_vault_id: attachment.blob_vault_id,
        storage_key: attachment.storage_key,
        encrypted_name: attachment.encrypted_name,
        encryption_iv: attachment.encryption_iv,
        encryption_algorithm: attachment.encryption_algorithm,
        encrypted_attachment_key: attachment.encrypted_attachment_key,
        attachment_key_iv: attachment.attachment_key_iv,
        attachment_key_algorithm: attachment.attachment_key_algorithm,
        encrypted_content_type: attachment.encrypted_content_type,
        encrypted_content_type_iv: attachment.encrypted_content_type_iv,
        envelope_version: attachment.envelope_version,
        file_size: attachment.file_size,
        uploaded_by: attachment.uploaded_by,
        created_at: attachment.created_at,
    }
}

fn has_the_same_key(
    source: &AuthorityAttachmentRecord,
    fetched: &AuthorityAttachmentRecord,
) -> bool {
    source.id == fetched.id
        && source.item_id == fetched.item_id
        && source.vault_id == fetched.vault_id
        && source.uploaded_by == fetched.uploaded_by
        && source.envelope_version == fetched.envelope_version
        && source.encrypted_attachment_key == fetched.encrypted_attachment_key
        && source.attachment_key_iv == fetched.attachment_key_iv
        && source.attachment_key_algorithm == fetched.attachment_key_algorithm
}

fn validate_name(name: &str) -> Result<(), RuntimeError> {
    if name.trim().is_empty() || name.len() > 255 {
        return Err(size_rejected(
            "Attachment name must contain between 1 and 255 UTF-8 bytes",
        ));
    }
    Ok(())
}

fn is_outdated(error: &RuntimeError) -> bool {
    error.code == RuntimeErrorCode::VaultKeySuperseded
}

fn size_rejected(message: &str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::SizeRejected, message)
}

fn retryable(message: impl Into<String>) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::RetryableTransport, message)
}

fn denied(message: &str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::AccessDenied, message)
}

fn missing(message: &str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::AuthorityMissing, message)
}

fn sink_missing() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::SinkFailure,
        "a download needs somewhere to go",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sealed_file_is_as_long_as_its_size_says() {
        for bytes in [0, 1, 2, 3, 4, 100, 30_001] {
            let scope = AttachmentBlobScope::new("vault".into(), "file".into(), "user".into());
            let mut encryptor = AttachmentBlobEncryptor::new([7; 32], scope).unwrap();
            let mut sealed = encryptor.push(&vec![b'x'; bytes]).unwrap();
            sealed.extend(encryptor.finish().unwrap().final_chunk);
            assert_eq!(sealed.len() as u64, sealed_size(bytes as u64).unwrap());
        }
        assert!(sealed_size(i32::MAX as u64).is_ok());
        for bytes in [u64::MAX, u64::MAX / 4 * 3, u64::MAX / 8 * 5] {
            let refused = sealed_size(bytes).unwrap_err();
            assert_eq!(refused.code, RuntimeErrorCode::SizeRejected);
        }
    }
}

/// A bounded file kept only during an import or a move between Accounts.
#[derive(Clone, Default)]
pub(super) struct HeldFile(Arc<Mutex<VecDeque<Zeroizing<Vec<u8>>>>>);

impl HeldFile {
    pub(super) fn parts(&self) -> std::sync::MutexGuard<'_, VecDeque<Zeroizing<Vec<u8>>>> {
        self.0.lock().expect("held file lock poisoned")
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
impl FileTarget for HeldFile {
    async fn write(&mut self, bytes: &[u8]) -> Result<(), RuntimeError> {
        self.parts().push_back(Zeroizing::new(bytes.to_vec()));
        Ok(())
    }

    fn finish(self: Box<Self>) -> Result<(), RuntimeError> {
        Ok(())
    }
}

#[cfg_attr(target_arch = "wasm32", async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait)]
impl FileSource for HeldFile {
    async fn read(&mut self, max_bytes: usize) -> Result<Zeroizing<Vec<u8>>, RuntimeError> {
        let mut parts = self.parts();
        let mut part = parts.pop_front().unwrap_or_default();
        if part.len() > max_bytes {
            parts.push_front(Zeroizing::new(part[max_bytes..].to_vec()));
            part = Zeroizing::new(part[..max_bytes].to_vec());
        }
        Ok(part)
    }
}
