//! Moving an Item to another Account. No Server knows both, so this Device copies it, opens the copy
//! and only then moves the original to the Trash.
//!
//! It needs both Servers and never waits for one. When something fails, the copy goes to the Trash and
//! the original stays. When the app ends in between, there are two Items, and never none.
use super::attachment::{item_and_vault, Upload};
use super::create::{content_id, writable_vault, ExistingItemIntent, ItemChange};
use super::export::open_whole;
use super::foreground_server::ForegroundServerFlow;
use super::item_content::{decrypt_item, SealedItem};
use super::*;
use crate::{replica::AuthorityItemRecord, AttachmentProjection, ItemDraft};
use async_trait::async_trait;
use std::collections::VecDeque;

const UNREACHABLE: RuntimeErrorCode = RuntimeErrorCode::ConnectionRequired;

pub(super) struct MoveToAccount {
    pub(super) account_id: AccountId,
    pub(super) item_id: String,
    pub(super) target_account_id: AccountId,
    pub(super) target_vault_id: String,
}

/// The new Item, and the work that creates it.
struct Copy {
    item_id: String,
    operation_id: String,
    /// The original may be in the Trash, so whatever ends the Move leaves this one.
    is_needed: bool,
}

/// What the person sees now, and what the Server says about it.
struct Original {
    record: AuthorityItemRecord,
    content: ItemDraft,
    files: Vec<AttachmentProjection>,
}

impl Runtime {
    /// Runs in the Session of the original. The one of the target may end as well.
    pub(super) async fn move_item_to_account(
        &self,
        request: MoveToAccount,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        if request.account_id == request.target_account_id {
            return Err(RuntimeError::invariant("this is a Move within one Account"));
        }
        let target = self.session(&request.target_account_id)?;
        let mut copy = None;
        let work = Box::pin(self.copy_and_trash(&request, &mut copy, &cancellation));
        let transfers = target.transfers();
        let work = transfers.run(&cancellation, work);
        let moved = target.alive.run(&cancellation, work).await;
        match (moved, copy) {
            (Ok(()), Some(copy)) => Ok(RuntimeResponse::ItemMovedToAccount {
                account_id: request.target_account_id,
                item_id: copy.item_id,
            }),
            (moved, copy) => {
                if let Some(copy) = copy.filter(|copy| !copy.is_needed) {
                    self.discard_copy(request.target_account_id, copy).await;
                }
                Err(moved.err().unwrap_or_else(changed_meanwhile))
            }
        }
    }

    async fn copy_and_trash(
        &self,
        request: &MoveToAccount,
        made: &mut Option<Copy>,
        cancellation: &RequestCancellation,
    ) -> Result<(), RuntimeError> {
        let (from, to) = (&request.account_id, &request.target_account_id);
        self.fetch_from_server(from, cancellation).await?;
        self.fetch_from_server(to, cancellation).await?;
        let original = self.original(request, cancellation).await?;
        writable_vault(&*self.require_snapshot(to)?, &request.target_vault_id)?;

        let vault_id = &request.target_vault_id;
        let created = self
            .accept_new_item(to.clone(), cancellation.clone(), |_, _| {
                Ok((vault_id.clone(), original.content.clone()))
            })
            .await?;
        let RuntimeResponse::Accepted {
            operation_id,
            item_id,
            ..
        } = created
        else {
            return Err(RuntimeError::invariant("a new Item is accepted work"));
        };
        let copy = made.insert(Copy {
            item_id,
            operation_id,
            is_needed: false,
        });
        // From here on the Server has it.
        self.at_the_server(to, &copy.item_id, cancellation).await?;
        for file in &original.files {
            self.copy_file(from, file, to, &copy.item_id, cancellation)
                .await?;
        }
        if original.record.favorite {
            let item_id = copy.item_id.clone();
            self.accept_favorite(to.clone(), item_id, true, cancellation.clone())
                .await?;
        }
        self.check_copy(to, &copy.item_id, &original, cancellation)
            .await?;
        self.fetch_from_server(from, cancellation).await?;
        copy.is_needed = true;
        let is_back = match self.trash_unchanged(from, &original.record).await {
            Ok(trashed) => self.look_again(from, &original.record, trashed).await?,
            Err(error) => {
                copy.is_needed = false;
                return Err(error);
            }
        };
        copy.is_needed = !is_back;
        if is_back {
            return Err(changed_meanwhile());
        }
        Ok(())
    }

    /// Somebody may have added a file after the last look and before the Trash. It is not in the copy, so
    /// the original comes back. The same happens if the Server refused the Trash.
    ///
    /// Without an answer the copy counts. The original is in the Trash with everything that it has.
    ///
    /// Answers whether the Server has the original outside of the Trash. That this Device has noted it is not enough:
    /// a sign-out takes along what was not sent.
    async fn look_again(
        &self,
        account_id: &AccountId,
        copied: &AuthorityItemRecord,
        trashed: String,
    ) -> Result<bool, RuntimeError> {
        let never = RequestCancellation::new();
        let item_id = copied.id.clone();
        match self.at_the_server(account_id, &item_id, &never).await {
            Ok(state) => {
                let now = state.item(&item_id);
                if now.is_none_or(|now| now.attachments == copied.attachments) {
                    return Ok(false);
                }
                let back = ItemChange::restore(account_id.clone(), item_id.clone());
                self.accept_item_change(back, never.clone()).await?;
            }
            Err(error) if error.code == RuntimeErrorCode::NotApplied => {
                let let_go = self.dismiss_unsaved_change(account_id.clone(), trashed);
                let_go.await?;
            }
            Err(_) => return Ok(false),
        }
        let state = self.at_the_server(account_id, &item_id, &never).await;
        let is_active = |state: Arc<AccountState>| {
            let item = state.item(&item_id);
            item.is_some_and(|item| item.deleted_at.is_none())
        };
        Ok(state.is_ok_and(is_active))
    }

    async fn fetch_from_server(
        &self,
        account_id: &AccountId,
        cancellation: &RequestCancellation,
    ) -> Result<(), RuntimeError> {
        let fetched = self.fetch_now(account_id, cancellation).await;
        fetched.map_err(|error| match error.code {
            RuntimeErrorCode::RetryableTransport => RuntimeError::new(UNREACHABLE, error.message),
            _ => error,
        })
    }

    /// The Account once the Server has every change of the Item.
    async fn at_the_server(
        &self,
        account_id: &AccountId,
        item_id: &str,
        cancellation: &RequestCancellation,
    ) -> Result<Arc<AccountState>, RuntimeError> {
        let of_the_item = |change: &OperationRecord| change.changes_item(item_id);
        let flow = ForegroundServerFlow::open_after(
            self,
            account_id,
            of_the_item,
            cancellation,
            UNREACHABLE,
        );
        Ok(flow.await?.expected)
    }

    /// Everything that a copy needs. Nothing has happened yet if something of it is missing.
    async fn original(
        &self,
        request: &MoveToAccount,
        cancellation: &RequestCancellation,
    ) -> Result<Original, RuntimeError> {
        let (account_id, item_id) = (&request.account_id, &request.item_id);
        let state = self
            .at_the_server(account_id, item_id, cancellation)
            .await?;
        let (record, _) = item_and_vault(&state, item_id)?;
        writable_vault(&state, &record.vault_id)?;
        let session = self.session(account_id)?;
        let shown = session.shown();
        let items = shown.items.iter();
        let item = items
            .filter(|item| item.deleted_at.is_none())
            .find(|item| item.item_id == *item_id)
            .ok_or_else(changed_meanwhile)?;
        // A file that nobody can open is not in the list, and it would be lost.
        if item.attachments.len() != record.attachments.len() {
            return Err(RuntimeError::new(
                RuntimeErrorCode::SourceFailure,
                "a file of the Item cannot be opened",
            ));
        }
        Ok(Original {
            content: open_whole(&state, &session, item)?,
            files: item.attachments.clone(),
            record,
        })
    }

    async fn copy_file(
        &self,
        from: &AccountId,
        file: &AttachmentProjection,
        to: &AccountId,
        item_id: &str,
        cancellation: &RequestCancellation,
    ) -> Result<(), RuntimeError> {
        let held = HeldFile::default();
        let mut target = Some(RequestFile::Target(Box::new(held.clone())));
        self.download_attachment(
            from.clone(),
            file.attachment_id.clone(),
            &mut target,
            cancellation.clone(),
        )
        .await?;
        let upload = Upload {
            account_id: to.clone(),
            item_id: item_id.to_owned(),
            name: file.name.clone(),
            content_type: file.content_type.clone(),
            file_size: u64::try_from(file.file_size).unwrap_or(0),
            vault_id: None,
        };
        let mut source = Some(RequestFile::Source(Box::new(held)));
        self.upload_attachment(upload, &mut source, cancellation.clone())
            .await?;
        Ok(())
    }

    /// Opens what the Server has now. An upload has proved every file itself.
    async fn check_copy(
        &self,
        account_id: &AccountId,
        item_id: &str,
        original: &Original,
        cancellation: &RequestCancellation,
    ) -> Result<(), RuntimeError> {
        let state = self
            .at_the_server(account_id, item_id, cancellation)
            .await?;
        let (copy, vault) = item_and_vault(&state, item_id)?;
        let keys = &self.session(account_id)?.keys;
        let sealed = SealedItem::from_authority(&copy);
        let content = decrypt_item(keys, &state.user_id, &vault, &sealed, &copy.category)?;
        let is_whole = content_id(&content) == content_id(&original.content)
            && copy.attachments.len() == original.files.len()
            && copy.deleted_at.is_none();
        is_whole.then_some(()).ok_or_else(changed_meanwhile)
    }

    /// In one step with the last look at the original, so that no change of it gets lost. Nobody can
    /// give up here: an error has to mean that the original is still there. Answers the Operation.
    async fn trash_unchanged(
        &self,
        account_id: &AccountId,
        copied: &AuthorityItemRecord,
    ) -> Result<String, RuntimeError> {
        let never = RequestCancellation::new();
        let work = self.accept_work(account_id, &never, |state, session, now| {
            let current = state.item(&copied.id);
            let is_unchanged = state.waiting_change_of(&copied.id).is_none()
                && current.is_some_and(|current| {
                    current.version == copied.version
                        && current.vault_id == copied.vault_id
                        && current.attachments == copied.attachments
                });
            if !is_unchanged {
                return Err(changed_meanwhile());
            }
            let intent = ExistingItemIntent::Trash;
            let operation = self.prepare_existing_item_operation(
                state,
                &session.keys,
                &copied.id,
                intent,
                now,
            )?;
            Ok((operation, ()))
        });
        Ok(work.await?.operation_id)
    }

    /// As far as this Device still can. Two Items are better than none.
    async fn discard_copy(&self, account_id: AccountId, copy: Copy) {
        let trash = ItemChange::trash(account_id.clone(), copy.item_id);
        let trashed = self.accept_item_change(trash, RequestCancellation::new());
        if trashed.await.is_err() {
            // The Server refused to create it, so there is only the change that was not saved.
            let _ = self
                .dismiss_unsaved_change(account_id, copy.operation_id)
                .await;
        }
    }
}

/// A file on its way from one Account to the other. It is never written anywhere.
#[derive(Clone, Default)]
struct HeldFile(Arc<Mutex<VecDeque<Zeroizing<Vec<u8>>>>>);

impl HeldFile {
    fn parts(&self) -> std::sync::MutexGuard<'_, VecDeque<Zeroizing<Vec<u8>>>> {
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

fn changed_meanwhile() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::NotApplied,
        "the Item is not the one any more that was to be moved",
    )
}
