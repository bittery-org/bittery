use super::former_members::moment;
use super::vault_key::{
    open_sealing_key, sealing_key, unwrap_vault_key, wrap_key_of_its_own, wrap_sealing_key,
    VaultKeyMaterial,
};
use super::*;
use crate::{
    http_transport::{HttpHeader, HttpMethod},
    protocol::DraftPlace,
    replica::{
        AuthorityItemCategory, AuthorityItemRecord, AuthorityVaultRecord, AuthorityVaultRole,
        ImmutableHttpRequest, ItemOverlay, OperationKind, RejectionCode, ResourceRef, SealedUnder,
    },
    server_contract::{
        CreateItemBody, FavoriteBody, ItemCategory, MoveAttachmentBody, MoveItemBody,
        UpdateItemBody,
    },
    wire::secret_json,
    ItemDraft,
};
use bittery_crypto_core::{encrypt_with_aad, AadContext, EncryptedData};
use sha2::{Digest, Sha256};
use std::sync::LazyLock;
use zeroize::{Zeroize, Zeroizing};

/// Preserve the existing Login history policy at the Core acceptance boundary.
pub(super) fn apply_login_password_history(
    login: &mut crate::LoginItemData,
    previous_password: Option<&str>,
    changed_at: &str,
) {
    let mut candidates = std::mem::take(&mut login.password_history);
    if let Some(previous) = previous_password
        .filter(|password| !password.is_empty() && Some(*password) != login.password.as_deref())
    {
        candidates.insert(
            0,
            crate::PasswordHistoryEntry {
                password: previous.to_owned(),
                changed_at: changed_at.to_owned(),
            },
        );
    }
    for mut entry in candidates {
        if !entry.password.is_empty()
            && !entry.changed_at.is_empty()
            && Some(entry.password.as_str()) != login.password.as_deref()
            && login.password_history.len() < 10
            && !login
                .password_history
                .iter()
                .any(|kept| kept.password == entry.password)
        {
            login.password_history.push(entry);
        } else {
            entry.password.zeroize();
            entry.changed_at.zeroize();
        }
    }
}

/// The next change moves the time of the Item, and the history must not name one after the time it had. A
/// clock that was ahead has written such a time.
fn date_history(login: &mut crate::LoginItemData, item: &AuthorityItemRecord) {
    let latest = moment(&item.updated_at);
    for entry in &mut login.password_history {
        if latest.is_some_and(|latest| moment(&entry.changed_at) > Some(latest)) {
            entry.changed_at.clone_from(&item.updated_at);
        }
    }
}

fn remove_passkeys(draft: &mut ItemDraft, removed: &[String]) {
    if let ItemDraft::Login(login) = draft {
        login
            .passkeys
            .retain(|passkey| !removed.contains(&passkey.credential_id));
    }
}

/// Tells one content of an Item from another. Only this Runtime can compare, so it says nothing about
/// the content to anybody else.
pub(super) fn content_id(content: &ItemDraft) -> String {
    static SALT: LazyLock<[u8; 32]> = LazyLock::new(bittery_crypto_core::generate_encryption_key);
    let content = Zeroizing::new(item_plaintext(content).unwrap_or_default());
    let salted = Sha256::new_with_prefix(*SALT).chain_update(content.as_bytes());
    hex::encode(salted.finalize())
}

/// Why an edit no longer fits the Item it was made for.
pub(super) fn edit_conflict(
    state: &AccountState,
    material: &VaultKeyMaterial,
    current: Option<&(AuthorityItemRecord, Option<SealedUnder>)>,
    guard: &crate::protocol::ItemEditGuard,
) -> Result<Option<RejectionCode>, RuntimeError> {
    let Some((item, content_key)) = current else {
        return Ok(Some(RejectionCode::ItemNotFound));
    };
    if item.vault_id != guard.vault_id {
        return Ok(Some(RejectionCode::SourceVaultMismatch));
    }
    if item.deleted_at.is_some() {
        return Ok(Some(RejectionCode::ItemTrashed));
    }
    let vault = state.vault(&item.vault_id).ok_or_else(|| {
        RuntimeError::invariant("the selected Vault is not visible in this Replica")
    })?;
    if vault.role == AuthorityVaultRole::ReadOnly {
        return Ok(Some(RejectionCode::VaultReadOnly));
    }
    let content = open_current(state, material, vault, item, content_key.as_ref())?;
    let content = super::item_content::decode_item_plaintext(&content, &item.category)?;
    let is_same = content_id(&content) == guard.content_id;
    Ok((!is_same).then_some(RejectionCode::ItemVersionConflict))
}

pub(super) struct ZeroizingJsonValue(serde_json::Value);

impl ZeroizingJsonValue {
    pub(super) fn new(value: serde_json::Value) -> Self {
        Self(value)
    }

    pub(super) fn as_value(&self) -> &serde_json::Value {
        &self.0
    }

    #[cfg(test)]
    pub(super) fn wipe_now_for_test(&mut self) -> Vec<usize> {
        let mut wiped_lengths = Vec::new();
        wipe_json_value(&mut self.0, &mut |value| wiped_lengths.push(value.len()));
        wiped_lengths
    }
}

impl Drop for ZeroizingJsonValue {
    fn drop(&mut self) {
        wipe_json_value(&mut self.0, &mut |_| {});
    }
}

fn wipe_json_value(value: &mut serde_json::Value, wiped: &mut impl FnMut(&str)) {
    match value {
        serde_json::Value::String(secret) => {
            secret.zeroize();
            wiped(secret);
        }
        serde_json::Value::Array(values) => {
            for value in values.iter_mut() {
                wipe_json_value(value, wiped);
            }
            values.clear();
        }
        serde_json::Value::Object(values) => {
            for (mut key, mut value) in std::mem::take(values) {
                key.zeroize();
                wiped(&key);
                wipe_json_value(&mut value, wiped);
            }
        }
        serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::Number(_) => {}
    }
    *value = serde_json::Value::Null;
}

/// A newly created Item is version one, and its ciphertext is bound to that revision.
const CREATE_ITEM_ENCRYPTION_VERSION: i32 = 1;

/// The concrete route a create Operation will always send to.
pub(crate) fn create_item_path(vault_id: &str, item_id: &str) -> String {
    format!("/api/v1/vaults/{vault_id}/items/{item_id}")
}

#[derive(Clone)]
pub(super) enum ExistingItemIntent {
    Update {
        draft: Box<ItemDraft>,
        guard: crate::protocol::ItemEditGuard,
        removed_passkeys: Vec<String>,
        /// Where the Item goes with this edit, if it does not stay.
        target_vault_id: Option<String>,
    },
    AddPasskey {
        passkey: Zeroizing<crate::Passkey>,
    },
    SetPassword {
        password: crate::SecretString,
    },
    SetCode {
        link: crate::SecretString,
    },
    /// A website that belongs to the Login from now on, or does not any more.
    SetAddress {
        address: String,
        belongs: bool,
    },
    PrivateUpdate {
        draft: Box<ItemDraft>,
    },
    Trash,
    Restore,
    Move {
        target_vault_id: String,
        /// What it says from now on. Without it the Item stays as it is.
        content: Option<Box<ItemDraft>>,
    },
    PermanentlyDelete,
}

/// What a person does with one Item that is here.
pub(super) struct ItemChange {
    account_id: AccountId,
    item_id: String,
    intent: ExistingItemIntent,
    browser: Option<Box<crate::ItemEditGuard>>,
}

impl ItemChange {
    pub(super) fn trash(account_id: AccountId, item_id: String) -> Self {
        Self {
            account_id,
            item_id,
            intent: ExistingItemIntent::Trash,
            browser: None,
        }
    }

    pub(super) fn restore(account_id: AccountId, item_id: String) -> Self {
        Self {
            account_id,
            item_id,
            intent: ExistingItemIntent::Restore,
            browser: None,
        }
    }

    pub(super) fn add_passkey(
        account_id: AccountId,
        item_id: String,
        passkey: Zeroizing<crate::Passkey>,
        browser: Option<Box<crate::ItemEditGuard>>,
    ) -> Self {
        Self {
            account_id,
            item_id,
            intent: ExistingItemIntent::AddPasskey { passkey },
            browser,
        }
    }

    pub(super) fn for_browser(mut self, guard: crate::ItemEditGuard) -> Self {
        self.browser = Some(Box::new(guard));
        self
    }

    /// Gives a request back that is none.
    pub(super) fn of(request: RuntimeRequest) -> Result<Self, Box<RuntimeRequest>> {
        use RuntimeRequest as Request;
        let (account_id, item_id, intent) = match request {
            Request::UpdateItem {
                account_id,
                item_id,
                guard,
                draft,
                removed_passkeys,
                target_vault_id,
            } => {
                let target_vault_id = target_vault_id.filter(|id| *id != guard.vault_id);
                let intent = ExistingItemIntent::Update {
                    draft: Box::new(draft),
                    guard,
                    removed_passkeys,
                    target_vault_id,
                };
                (account_id, item_id, intent)
            }
            Request::SetLoginAddress {
                account_id,
                item_id,
                address,
                belongs,
            } => {
                let intent = ExistingItemIntent::SetAddress { address, belongs };
                (account_id, item_id, intent)
            }
            Request::SetLoginPassword {
                account_id,
                item_id,
                password,
            } => (
                account_id,
                item_id,
                ExistingItemIntent::SetPassword { password },
            ),
            Request::SetLoginCode {
                account_id,
                item_id,
                link,
            } => (account_id, item_id, ExistingItemIntent::SetCode { link }),
            Request::TrashItem {
                account_id,
                item_id,
            } => (account_id, item_id, ExistingItemIntent::Trash),
            Request::RestoreItem {
                account_id,
                item_id,
            } => (account_id, item_id, ExistingItemIntent::Restore),
            Request::MoveItem {
                account_id,
                item_id,
                target_vault_id,
            } => {
                let intent = ExistingItemIntent::Move {
                    target_vault_id,
                    content: None,
                };
                (account_id, item_id, intent)
            }
            Request::PermanentlyDeleteItem {
                account_id,
                item_id,
            } => (account_id, item_id, ExistingItemIntent::PermanentlyDelete),
            other => return Err(Box::new(other)),
        };
        Ok(Self {
            account_id,
            item_id,
            intent,
            browser: None,
        })
    }
}

impl Runtime {
    pub(super) async fn accept_create_login_item(
        &self,
        account_id: AccountId,
        vault_id: String,
        draft: ItemDraft,
        automatic_for: Option<&str>,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        if matches!(&draft, ItemDraft::Login(login) if !login.passkeys.is_empty()) {
            return Err(RuntimeError::invariant(
                "ordinary Item creation cannot submit private credentials",
            ));
        }
        let mut draft = draft;
        item_form::rewrite(&mut draft, None);
        if let Some(field) = item_form::wrong_line(&draft, None) {
            return Ok(RuntimeResponse::ItemDraftRefused { field });
        }
        self.accept_new_item(account_id, cancellation, |state, session| {
            // The Vault can change from personal to Team after the page submits.
            if let Some(origin) = automatic_for {
                let vault = writable_vault(state, &vault_id)?;
                let personal = vault.vault_type == crate::replica::AuthorityVaultType::Personal
                    && state.may_be_suggested(vault)
                    && vault
                        .members
                        .iter()
                        .all(|member| member.user_id == state.user_id);
                let made_here = matches!(&draft, ItemDraft::Login(login)
                    if login.url.as_deref() == Some(origin) &&
                        made_passwords::made_here(state, session, self.clock.now_ms()?,
                            origin, login.password.as_deref().unwrap_or_default()));
                if !personal || !made_here {
                    return Err(RuntimeError::new(
                        RuntimeErrorCode::AccessDenied,
                        "saving this Login requires a choice",
                    ));
                }
            }
            Ok((vault_id.clone(), draft.clone()))
        })
        .await
    }

    /// Creates an Item from a draft that is chosen from what is stored at that moment.
    pub(super) async fn accept_new_item(
        &self,
        account_id: AccountId,
        cancellation: RequestCancellation,
        mut select_draft: impl FnMut(
            &AccountState,
            &Session,
        ) -> Result<(String, ItemDraft), RuntimeError>,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let work = self
            .accept_work(&account_id, &cancellation, |state, session, now| {
                let (vault_id, draft) = select_draft(state, session)?;
                let keys = &session.keys;
                let operation = prepare_create(state, keys, &vault_id, &draft, now)?;
                let item_id = operation.target.item_id().unwrap_or_default().to_owned();
                Ok((operation, item_id))
            })
            .await?;
        Ok(RuntimeResponse::Accepted {
            operation_id: work.operation_id,
            item_id: work.value,
            replica_revision: work.replica_revision,
        })
    }

    /// Renaming a file raises the version of its Item, so a change waits for that one answer.
    pub(super) async fn item_turn(
        &self,
        account_id: &AccountId,
        item_id: &str,
        cancellation: &RequestCancellation,
    ) -> Result<tokio::sync::OwnedMutexGuard<()>, RuntimeError> {
        let item = (account_id.clone(), item_id.to_owned());
        tokio::select! {
            biased;
            () = cancellation.cancelled() => Err(super::session::ended_meanwhile()),
            turn = self.item_changes.lock(&item) => Ok(turn),
        }
    }

    pub(super) async fn accept_item_change(
        &self,
        change: ItemChange,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        let ItemChange {
            account_id,
            item_id,
            mut intent,
            browser,
        } = change;
        let _item = self.item_turn(&account_id, &item_id, &cancellation).await?;
        if let ExistingItemIntent::Update { draft, guard, .. } = &mut intent {
            if let Some(field) = self.read_changed_form(&account_id, draft, guard)? {
                return Ok(RuntimeResponse::ItemDraftRefused { field });
            }
        }
        let is_form = matches!(intent, ExistingItemIntent::Update { .. });
        let work = self
            .accept_work(&account_id, &cancellation, |state, session, now| {
                let (keys, intent) = (&session.keys, intent.clone());
                // Check the version inside the writer, including when a competing Sync
                // makes us retry. Only the exact Item and Vault shown may be changed.
                if let Some(guard) = browser.as_deref() {
                    let current = state.current_item(&item_id);
                    if guard.item_id != item_id
                        || edit_conflict(state, keys, current.as_ref(), guard)?.is_some()
                    {
                        return Err(RuntimeError::new(
                            RuntimeErrorCode::AccessDenied,
                            "the selected Login changed",
                        ));
                    }
                }
                let operation =
                    self.prepare_existing_item_operation(state, keys, &item_id, intent, now)?;
                if operation.kind == OperationKind::MoveItem {
                    device_notes::follow_item(state, keys, &item_id, operation.vault_id());
                }
                let rejected = operation.rejected;
                Ok((operation, rejected))
            })
            .await?;
        if is_form {
            let item_id = item_id.clone();
            self.end_draft(&account_id, &DraftPlace::Item { item_id });
        }
        if let Some(code) = work.value {
            return Ok(RuntimeResponse::ItemEditNotSaved {
                operation_id: work.operation_id,
                rejection_code: spelled(code),
            });
        }
        Ok(RuntimeResponse::Accepted {
            operation_id: work.operation_id,
            item_id,
            replica_revision: work.replica_revision,
        })
    }

    /// Stars an Item for this person. It raises no version, so whatever else waits for the Item goes
    /// on as if it was not there. Only a creation has to arrive first.
    pub(super) async fn accept_favorite(
        &self,
        account_id: AccountId,
        item_id: String,
        favorite: bool,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let body = serde_json::to_vec(&FavoriteBody { favorite })
            .map_err(|_| operation_serialization_error())?;
        let work = self.accept_work(&account_id, &cancellation, |state, _, now| {
            let current = state.current_item(&item_id);
            let (item, _) = current.ok_or_else(|| {
                RuntimeError::invariant("the selected Item is not there any more")
            })?;
            if state.vault(&item.vault_id).is_none() {
                return Err(RuntimeError::invariant(
                    "the selected Vault is not visible in this Replica",
                ));
            }
            let operation = OperationRecord {
                operation_id: bittery_crypto_core::generate_uuid(),
                accepted_as: None,
                stands_for: Vec::new(),
                accepted_at: now.to_owned(),
                kind: OperationKind::SetItemFavorite,
                came_from: Vec::new(),
                target: ResourceRef::Item {
                    item_id: item_id.clone(),
                    vault_id: item.vault_id,
                },
                request: ImmutableHttpRequest {
                    method: HttpMethod::Patch,
                    path: format!("/api/v1/items/{item_id}/favorite"),
                    headers: vec![content_type("application/merge-patch+json")],
                    body: body.clone(),
                },
                overlay: None,
                sealed_under: None,
                superseded: false,
                applied: false,
                rejected: None,
                position: 0,
            };
            Ok((operation, ()))
        });
        let work = work.await?;
        Ok(RuntimeResponse::Accepted {
            operation_id: work.operation_id,
            item_id,
            replica_revision: work.replica_revision,
        })
    }

    /// The next change of an Item, on top of everything that still waits.
    pub(super) fn prepare_existing_item_operation(
        &self,
        state: &AccountState,
        material: &VaultKeyMaterial,
        item_id: &str,
        intent: ExistingItemIntent,
        accepted_at: &str,
    ) -> Result<OperationRecord, RuntimeError> {
        let current = state.current_item(item_id);
        let intent = match intent {
            ExistingItemIntent::Update {
                mut draft,
                guard,
                removed_passkeys,
                target_vault_id,
            } => {
                if guard.item_id != item_id {
                    return Err(RuntimeError::invariant(
                        "the edit guard belongs to another Item",
                    ));
                }
                // Not even encrypted: a key of this Device would open it on the way.
                let place = target_vault_id.as_ref().unwrap_or(&guard.vault_id);
                if !state.stays(&guard.vault_id) || !state.stays(place) {
                    return Err(RuntimeError::new(
                        RuntimeErrorCode::AuthorityMissing,
                        "the selected Item is not there any more",
                    ));
                }
                let conflict = edit_conflict(state, material, current.as_ref(), &guard)?;
                let theirs = conflict.and_then(|_| {
                    let theirs = versions::current_content(state, material, item_id).ok()?;
                    draft.keep_what_no_form_decides(&theirs);
                    Some(theirs)
                });
                match (conflict, theirs) {
                    (None, _) => ExistingItemIntent::Update {
                        draft,
                        guard,
                        removed_passkeys,
                        target_vault_id,
                    },
                    (Some(RejectionCode::ItemVersionConflict), Some(theirs))
                        if versions::is_same(&draft, &theirs) =>
                    {
                        let mut draft = versions::with_the_rest_of(theirs, &draft, accepted_at);
                        remove_passkeys(&mut draft, &removed_passkeys);
                        new_content(Box::new(draft), target_vault_id)
                    }
                    // Nothing of the current Item may be overwritten, and nothing the person typed may
                    // get lost.
                    (Some(reason), _) => {
                        return keep_refused_form(
                            state,
                            material,
                            (&guard, place),
                            &draft,
                            reason,
                            accepted_at,
                        );
                    }
                }
            }
            intent => intent,
        };
        let (item, sealed_under) = current
            .ok_or_else(|| RuntimeError::invariant("the selected Item is not there any more"))?;
        let current = (&item, sealed_under.as_ref());
        self.prepare_change_of(state, material, current, intent, accepted_at)
    }

    /// The Server raises the version of an Item by one with every change. So a change can name the
    /// version that the one before it will reach, and nothing in between can be overwritten.
    pub(super) fn prepare_change_of(
        &self,
        state: &AccountState,
        master_unlock_key: &VaultKeyMaterial,
        (item, content_key): (&AuthorityItemRecord, Option<&SealedUnder>),
        intent: ExistingItemIntent,
        accepted_at: &str,
    ) -> Result<OperationRecord, RuntimeError> {
        let item_id = item.id.as_str();
        if item.version <= 0 {
            return Err(RuntimeError::invariant(
                "the selected Item cannot use the Item operation contract",
            ));
        }
        let source_vault = writable_vault(state, &item.vault_id)?;
        let open_login = || {
            let content = open_current(state, master_unlock_key, source_vault, item, content_key)?;
            match super::item_content::decode_item_plaintext(&content, &item.category)? {
                ItemDraft::Login(mut login) => {
                    date_history(&mut login, item);
                    Ok(login)
                }
                _ => Err(RuntimeError::invariant(
                    "only a Login Item can hold a credential",
                )),
            }
        };
        let intent = match intent {
            ExistingItemIntent::SetAddress { address, belongs } => {
                // Without a port it would count for every service at this host.
                if belongs && self.leaves_port_open(&address) {
                    return Err(RuntimeError::invariant(
                        "nobody knows which service this address means",
                    ));
                }
                let page = crate::websites::page(&address);
                let page =
                    page.ok_or_else(|| RuntimeError::invariant("this address is no website"))?;
                let website = crate::websites::website(&page);
                let mut login = open_login()?;
                login.urls.retain(|saved| *saved != website);
                if belongs && login.url.as_ref() != Some(&website) {
                    login.urls.push(website);
                }
                ExistingItemIntent::PrivateUpdate {
                    draft: Box::new(ItemDraft::Login(login)),
                }
            }
            ExistingItemIntent::SetPassword { password } => {
                let mut login = open_login()?;
                let previous = login.password.replace(password.to_string());
                let previous = previous.map(Zeroizing::new);
                let previous = previous.as_ref().map(|password| password.as_str());
                apply_login_password_history(&mut login, previous, accepted_at);
                ExistingItemIntent::PrivateUpdate {
                    draft: Box::new(ItemDraft::Login(login)),
                }
            }
            ExistingItemIntent::SetCode { link } => {
                let setup = super::totp_link::read(&link);
                let setup = setup
                    .ok_or_else(|| RuntimeError::invariant("this sets up no one-time codes"))?;
                let mut login = open_login()?;
                if login.totp_secret.is_some() {
                    return Err(RuntimeError::invariant(
                        "this Login makes one-time codes already",
                    ));
                }
                login.totp_secret = Some(setup.secret);
                login.totp_issuer = setup.issuer;
                login.totp_account_name = setup.account_name;
                login.totp_algorithm = Some(setup.algorithm);
                login.totp_digits = Some(setup.digits);
                login.totp_period = Some(setup.period);
                ExistingItemIntent::PrivateUpdate {
                    draft: Box::new(ItemDraft::Login(login)),
                }
            }
            ExistingItemIntent::AddPasskey { passkey } => {
                let mut login = open_login()?;
                login.passkeys.push(crate::Passkey::clone(&passkey));
                ExistingItemIntent::PrivateUpdate {
                    draft: Box::new(ItemDraft::Login(login)),
                }
            }
            ExistingItemIntent::Update {
                mut draft,
                removed_passkeys,
                target_vault_id,
                ..
            } => {
                let stored =
                    open_current(state, master_unlock_key, source_vault, item, content_key)?;
                complete_form(&mut draft, &stored, item, &removed_passkeys, accepted_at)?;
                new_content(draft, target_vault_id)
            }
            other => other,
        };
        // Whatever does not change the content still has to open what it shows.
        let mut sealed_under = content_key.cloned();
        let mut overlay = ItemOverlay {
            category: item.category.clone(),
            encrypted_data: item.encrypted_data.clone(),
            encryption_iv: item.encryption_iv.clone(),
            encryption_algorithm: item.encryption_algorithm.clone(),
            encryption_version: item.encryption_version,
            encrypted_by_user_id: item.encrypted_by_user_id.clone(),
            version: item.version.checked_add(1).ok_or_else(|| {
                RuntimeError::new(
                    RuntimeErrorCode::InvariantViolation,
                    "Item version overflowed",
                )
            })?,
            created_at: item.created_at.clone(),
            updated_at: accepted_at.to_owned(),
            deleted_at: item.deleted_at.clone(),
            attachments: item.attachments.clone(),
            permanently_deleted: false,
        };
        let expected_version = item.version;
        let if_match = HttpHeader {
            name: "If-Match".into(),
            value: format!("\"{expected_version}\""),
        };
        let came_from = match &intent {
            ExistingItemIntent::Move {
                content: Some(_), ..
            } => vec![item.vault_id.clone()],
            _ => Vec::new(),
        };
        let (kind, method, path, mut headers, body, operation_vault_id) = match intent {
            ExistingItemIntent::PrivateUpdate { draft } => {
                require_same_category(&draft, item)?;
                let vault_key = sealing_key(state, source_vault, master_unlock_key)?;
                let plaintext = Zeroizing::new(item_plaintext(&draft).map_err(|_| {
                    RuntimeError::new(
                        RuntimeErrorCode::InvariantViolation,
                        "Login draft could not be serialized",
                    )
                })?);
                let sealed = encrypt_with_aad(
                    &plaintext,
                    &vault_key,
                    &AadContext {
                        vault_id: item.vault_id.clone(),
                        entity_id: item.id.clone(),
                        entity_type: "item".into(),
                        version: overlay.version as u64,
                        user_id: state.user_id.clone(),
                    },
                )
                .map_err(|_| {
                    RuntimeError::new(
                        RuntimeErrorCode::InvariantViolation,
                        "Login draft could not be encrypted",
                    )
                })?;
                require_storable_item(&sealed.ciphertext)?;
                overlay.encrypted_data = sealed.ciphertext.clone();
                overlay.encryption_iv = sealed.iv.clone();
                overlay.encryption_algorithm = sealed.algorithm.clone();
                overlay.encryption_version = overlay.version;
                overlay.encrypted_by_user_id = state.user_id.clone();
                sealed_under =
                    wrap_sealing_key(source_vault, &state.user_id, &vault_key, master_unlock_key);
                let body = serde_json::to_vec(&UpdateItemBody {
                    vault_id: item.vault_id.clone(),
                    vault_key_version: source_vault.key_version,
                    encrypted_data: Some(sealed.ciphertext),
                    encryption_algorithm: Some(sealed.algorithm),
                    encryption_iv: Some(sealed.iv),
                })
                .map_err(|_| operation_serialization_error())?;
                (
                    OperationKind::UpdateItem,
                    HttpMethod::Patch,
                    format!("/api/v1/items/{item_id}"),
                    vec![content_type("application/merge-patch+json")],
                    body,
                    item.vault_id.clone(),
                )
            }
            ExistingItemIntent::Trash => {
                overlay.deleted_at = Some(accepted_at.to_owned());
                (
                    OperationKind::TrashItem,
                    HttpMethod::Delete,
                    format!("/api/v1/items/{item_id}"),
                    Vec::new(),
                    Vec::new(),
                    item.vault_id.clone(),
                )
            }
            ExistingItemIntent::Restore => {
                overlay.deleted_at = None;
                (
                    OperationKind::RestoreItem,
                    HttpMethod::Post,
                    format!("/api/v1/items/{item_id}/restore"),
                    Vec::new(),
                    Vec::new(),
                    item.vault_id.clone(),
                )
            }
            ExistingItemIntent::Move {
                target_vault_id,
                content,
            } => {
                let target_vault = writable_vault(state, &target_vault_id)?;
                let source_key = Zeroizing::new(unwrap_vault_key(
                    source_vault,
                    &state.user_id,
                    master_unlock_key,
                )?);
                let plaintext = match &content {
                    Some(draft) => {
                        require_same_category(draft, item)?;
                        let plaintext = item_plaintext(draft);
                        Zeroizing::new(plaintext.map_err(|_| operation_serialization_error())?)
                    }
                    None => {
                        open_current(state, master_unlock_key, source_vault, item, content_key)?
                    }
                };
                super::item_content::decode_item_plaintext(&plaintext, &item.category)?;
                let target_key = sealing_key(state, target_vault, master_unlock_key)?;
                let sealed = encrypt_with_aad(
                    &plaintext,
                    &target_key,
                    &AadContext {
                        vault_id: target_vault_id.clone(),
                        entity_id: item.id.clone(),
                        entity_type: "item".into(),
                        version: overlay.version as u64,
                        user_id: state.user_id.clone(),
                    },
                )
                .map_err(|_| {
                    RuntimeError::new(
                        RuntimeErrorCode::InvariantViolation,
                        "the selected Item could not be sealed for its target Vault",
                    )
                })?;
                require_storable_item(&sealed.ciphertext)?;
                overlay.encrypted_data = sealed.ciphertext.clone();
                overlay.encryption_iv = sealed.iv.clone();
                overlay.encryption_algorithm = sealed.algorithm.clone();
                overlay.encryption_version = overlay.version;
                overlay.encrypted_by_user_id = state.user_id.clone();
                sealed_under =
                    wrap_sealing_key(target_vault, &state.user_id, &target_key, master_unlock_key);
                overlay.attachments = item
                    .attachments
                    .iter()
                    .map(|attachment| {
                        super::attachment::reseal_attachment(
                            attachment,
                            &source_key,
                            &target_vault_id,
                            &target_key,
                        )
                    })
                    .collect::<Result<_, _>>()?;
                let body = serde_json::to_vec(&MoveItemBody {
                    attachments: overlay
                        .attachments
                        .iter()
                        .zip(&item.attachments)
                        .map(|(moved, source)| MoveAttachmentBody {
                            attachment_id: moved.id.clone(),
                            expected_envelope_version: source.envelope_version,
                            encrypted_attachment_key: moved.encrypted_attachment_key.clone(),
                            attachment_key_iv: moved.attachment_key_iv.clone(),
                            attachment_key_algorithm: moved.attachment_key_algorithm.clone(),
                            encrypted_name: moved.encrypted_name.clone(),
                            encryption_iv: moved.encryption_iv.clone(),
                            encryption_algorithm: moved.encryption_algorithm.clone(),
                            encrypted_content_type: moved.encrypted_content_type.clone(),
                            encrypted_content_type_iv: moved.encrypted_content_type_iv.clone(),
                        })
                        .collect(),
                    encrypted_data: sealed.ciphertext,
                    encryption_algorithm: sealed.algorithm,
                    encryption_iv: sealed.iv,
                    source_vault_id: item.vault_id.clone(),
                    target_vault_id: target_vault_id.clone(),
                    target_vault_key_version: target_vault.key_version,
                })
                .map_err(|_| operation_serialization_error())?;
                require_storable_body(body.len(), SERVER_ITEM_BODY_BYTES)?;
                (
                    OperationKind::MoveItem,
                    HttpMethod::Post,
                    format!("/api/v1/items/{item_id}/moves"),
                    vec![content_type("application/json")],
                    body,
                    target_vault_id,
                )
            }
            ExistingItemIntent::PermanentlyDelete => {
                overlay.permanently_deleted = true;
                (
                    OperationKind::PermanentlyDeleteItem,
                    HttpMethod::Delete,
                    format!("/api/v1/items/{item_id}/permanent"),
                    Vec::new(),
                    Vec::new(),
                    item.vault_id.clone(),
                )
            }
            ExistingItemIntent::AddPasskey { .. }
            | ExistingItemIntent::SetAddress { .. }
            | ExistingItemIntent::SetPassword { .. }
            | ExistingItemIntent::SetCode { .. }
            | ExistingItemIntent::Update { .. } => {
                unreachable!("every new content was normalized to a private Update or a Move")
            }
        };
        headers.push(if_match);
        Ok(OperationRecord {
            operation_id: bittery_crypto_core::generate_uuid(),
            accepted_as: None,
            stands_for: Vec::new(),
            accepted_at: accepted_at.to_owned(),
            kind,
            came_from,
            target: ResourceRef::Item {
                item_id: item_id.to_owned(),
                vault_id: operation_vault_id,
            },
            request: ImmutableHttpRequest {
                method,
                path,
                headers,
                body,
            },
            overlay: Some(overlay),
            sealed_under,
            superseded: false,
            applied: false,
            rejected: None,
            position: 0,
        })
    }
}

/// One change also when the Item moves, so nobody in the Vault that it leaves ever gets the new content.
fn new_content(draft: Box<ItemDraft>, target_vault_id: Option<String>) -> ExistingItemIntent {
    match target_vault_id {
        Some(target_vault_id) => ExistingItemIntent::Move {
            target_vault_id,
            content: Some(draft),
        },
        None => ExistingItemIntent::PrivateUpdate { draft },
    }
}

fn require_same_category(
    draft: &ItemDraft,
    item: &AuthorityItemRecord,
) -> Result<(), RuntimeError> {
    if AuthorityItemCategory::from(server_item_category(draft.category())) != item.category {
        return Err(RuntimeError::invariant(
            "an Item update cannot change its category",
        ));
    }
    Ok(())
}

/// Adds what no form decides to what somebody wrote: the passkeys and the passwords from before.
fn complete_form(
    draft: &mut ItemDraft,
    stored: &str,
    item: &AuthorityItemRecord,
    removed_passkeys: &[String],
    accepted_at: &str,
) -> Result<(), RuntimeError> {
    require_same_category(draft, item)?;
    if matches!(&*draft, ItemDraft::Login(login) if !login.passkeys.is_empty()) {
        return Err(RuntimeError::invariant(
            "ordinary Item edits cannot submit private credentials",
        ));
    }
    let mut stored = super::item_content::decode_item_plaintext(stored, &item.category)?;
    if let ItemDraft::Login(stored) = &mut stored {
        date_history(stored, item);
    }
    draft.keep_what_no_form_decides(&stored);
    if let (ItemDraft::Login(login), ItemDraft::Login(stored)) = (&mut *draft, &mut stored) {
        login.passkeys = std::mem::take(&mut stored.passkeys);
        apply_login_password_history(login, stored.password.as_deref(), accepted_at);
    }
    stored.zeroize();
    remove_passkeys(draft, removed_passkeys);
    Ok(())
}

/// Keeps what somebody wrote for an Item that they can no longer change like this, until they save it as a
/// new one or let it go. It is never sent. If the Vault is gone together with its key, it is sealed under a
/// key of its own that only this Account opens, and a journey takes such a change away.
fn keep_refused_form(
    state: &AccountState,
    material: &VaultKeyMaterial,
    (guard, vault_id): (&crate::protocol::ItemEditGuard, &str),
    draft: &ItemDraft,
    reason: RejectionCode,
    accepted_at: &str,
) -> Result<OperationRecord, RuntimeError> {
    const VERSION: i32 = 1;
    let of_the_vault = state.vault(vault_id).and_then(|vault| {
        let key = sealing_key(state, vault, material).ok()?;
        let sealed_under = wrap_sealing_key(vault, &state.user_id, &key, material)?;
        Some((Zeroizing::new(key.to_vec()), sealed_under))
    });
    let of_its_own = || {
        let key = Zeroizing::new(bittery_crypto_core::generate_encryption_key().to_vec());
        let sealed_under = wrap_key_of_its_own(&key, &state.user_id, material)?;
        Some((key, sealed_under))
    };
    let (key, sealed_under) = of_the_vault
        .or_else(of_its_own)
        .ok_or_else(|| RuntimeError::invariant("the changed Item could not be kept"))?;
    let plaintext =
        Zeroizing::new(item_plaintext(draft).map_err(|_| operation_serialization_error())?);
    let context = AadContext {
        vault_id: vault_id.to_owned(),
        entity_id: guard.item_id.clone(),
        entity_type: "item".into(),
        version: VERSION as u64,
        user_id: state.user_id.clone(),
    };
    let sealed = encrypt_with_aad(&plaintext, &key, &context)
        .map_err(|_| RuntimeError::invariant("the changed Item could not be encrypted"))?;
    require_storable_item(&sealed.ciphertext)?;
    // A Move is no question about two versions: it can only be saved as a new Item over there.
    let (kind, came_from) = match vault_id == guard.vault_id {
        true => (OperationKind::UpdateItem, Vec::new()),
        false => (OperationKind::MoveItem, vec![guard.vault_id.clone()]),
    };
    Ok(OperationRecord {
        operation_id: bittery_crypto_core::generate_uuid(),
        accepted_as: None,
        stands_for: Vec::new(),
        accepted_at: accepted_at.to_owned(),
        kind,
        came_from,
        request: ImmutableHttpRequest {
            method: HttpMethod::Patch,
            path: format!("/api/v1/items/{}", guard.item_id),
            headers: Vec::new(),
            body: Vec::new(),
        },
        target: ResourceRef::Item {
            item_id: guard.item_id.clone(),
            vault_id: vault_id.to_owned(),
        },
        overlay: Some(ItemOverlay {
            category: AuthorityItemCategory::from(server_item_category(draft.category())),
            encrypted_data: sealed.ciphertext,
            encryption_iv: sealed.iv,
            encryption_algorithm: sealed.algorithm,
            encryption_version: VERSION,
            encrypted_by_user_id: state.user_id.clone(),
            version: VERSION,
            created_at: accepted_at.to_owned(),
            updated_at: accepted_at.to_owned(),
            deleted_at: None,
            attachments: Vec::new(),
            permanently_deleted: false,
        }),
        sealed_under: Some(sealed_under),
        superseded: false,
        applied: false,
        rejected: Some(reason),
        position: 0,
    })
}

/// The content of an Item under the key of its Vault, or under the one that a waiting change used.
pub(super) fn open_current(
    state: &AccountState,
    material: &VaultKeyMaterial,
    vault: &AuthorityVaultRecord,
    item: &AuthorityItemRecord,
    content_key: Option<&SealedUnder>,
) -> Result<Zeroizing<String>, RuntimeError> {
    let sealed = super::item_content::SealedItem::from_authority(item);
    let vault_key = Zeroizing::new(unwrap_vault_key(vault, &state.user_id, material)?);
    let content = super::item_content::open_sealed_item(&vault_key, &sealed);
    match (content, content_key) {
        (Err(_), Some(content_key)) => {
            let key = open_sealing_key(content_key, &item.vault_id, &state.user_id, material)?;
            super::item_content::open_sealed_item(&key, &sealed)
        }
        (content, _) => content,
    }
}

/// A Vault that takes new work: visible, not read only, and not about to be deleted.
pub(super) fn writable_vault<'a>(
    state: &'a AccountState,
    vault_id: &str,
) -> Result<&'a AuthorityVaultRecord, RuntimeError> {
    let vault = state.vault(vault_id).ok_or_else(|| {
        RuntimeError::invariant("the selected Vault is not visible in this Replica")
    })?;
    state.require_vault_accepting_work(vault_id)?;
    if vault.role == AuthorityVaultRole::ReadOnly {
        return Err(RuntimeError::invariant("the selected Vault is read only"));
    }
    Ok(vault)
}

/// Seals what a new Item says. It opens only for this Vault and this ID.
pub(super) fn seal_new_item(
    state: &AccountState,
    vault_key: &[u8],
    (vault_id, item_id): (&str, &str),
    draft: &ItemDraft,
) -> Result<EncryptedData, RuntimeError> {
    let plaintext = item_plaintext(draft)
        .map(Zeroizing::new)
        .map_err(|_| RuntimeError::invariant("the Item draft could not be serialized"))?;
    let scope = AadContext {
        vault_id: vault_id.to_owned(),
        entity_id: item_id.to_owned(),
        entity_type: "item".into(),
        version: CREATE_ITEM_ENCRYPTION_VERSION as u64,
        user_id: state.user_id.clone(),
    };
    let sealed = encrypt_with_aad(&plaintext, vault_key, &scope)
        .map_err(|_| RuntimeError::invariant("the Item draft could not be encrypted"))?;
    require_storable_item(&sealed.ciphertext)?;
    Ok(sealed)
}

/// Mints the final Item ID, seals the draft and builds the exact bytes that will be sent.
pub(super) fn prepare_create(
    state: &AccountState,
    material: &VaultKeyMaterial,
    vault_id: &str,
    draft: &ItemDraft,
    accepted_at: &str,
) -> Result<OperationRecord, RuntimeError> {
    let item_id = bittery_crypto_core::generate_uuid();
    prepare_create_as(state, material, (vault_id, item_id), draft, accepted_at)
}

/// The same for an Item that had an ID before. Other Devices know it by that.
pub(super) fn prepare_create_as(
    state: &AccountState,
    material: &VaultKeyMaterial,
    (vault_id, item_id): (&str, String),
    draft: &ItemDraft,
    accepted_at: &str,
) -> Result<OperationRecord, RuntimeError> {
    let vault = writable_vault(state, vault_id)?;
    let vault_key = sealing_key(state, vault, material)?;
    let sealed = seal_new_item(state, &vault_key, (vault_id, &item_id), draft)?;
    let body = serde_json::to_vec(&CreateItemBody {
        vault_key_version: vault.key_version,
        category: server_item_category(draft.category()),
        encrypted_data: sealed.ciphertext.clone(),
        encryption_algorithm: sealed.algorithm.clone(),
        encryption_iv: sealed.iv.clone(),
    })
    .map_err(|_| operation_serialization_error())?;
    Ok(OperationRecord {
        operation_id: bittery_crypto_core::generate_uuid(),
        accepted_as: None,
        stands_for: Vec::new(),
        accepted_at: accepted_at.to_owned(),
        kind: OperationKind::CreateItem,
        came_from: Vec::new(),
        request: ImmutableHttpRequest {
            method: HttpMethod::Put,
            path: create_item_path(vault_id, &item_id),
            headers: vec![content_type("application/json")],
            body,
        },
        target: ResourceRef::Item {
            item_id,
            vault_id: vault_id.to_owned(),
        },
        overlay: Some(ItemOverlay {
            category: AuthorityItemCategory::from(server_item_category(draft.category())),
            encrypted_data: sealed.ciphertext,
            encryption_iv: sealed.iv,
            encryption_algorithm: sealed.algorithm,
            encryption_version: CREATE_ITEM_ENCRYPTION_VERSION,
            encrypted_by_user_id: state.user_id.clone(),
            version: 1,
            created_at: accepted_at.to_owned(),
            updated_at: accepted_at.to_owned(),
            deleted_at: None,
            attachments: Vec::new(),
            permanently_deleted: false,
        }),
        sealed_under: wrap_sealing_key(vault, &state.user_id, &vault_key, material),
        superseded: false,
        applied: false,
        rejected: None,
        position: 0,
    })
}

/// The Server's `ITEM_CIPHERTEXT_BYTES`. A contract test compares it to the published schema.
pub(super) const SERVER_ITEM_CIPHERTEXT_BYTES: usize = 1024 * 1024;

/// The Server's `ITEM_BODY_LIMIT_BYTES`: one Item and the names and keys of its files.
const SERVER_ITEM_BODY_BYTES: usize = SERVER_ITEM_CIPHERTEXT_BYTES + 64 * 1024;

pub(super) fn require_storable_item(ciphertext: &str) -> Result<(), RuntimeError> {
    require_storable_body(ciphertext.len(), SERVER_ITEM_CIPHERTEXT_BYTES)
}

/// The Server refuses a larger request without an Operation outcome, so accepted work would be sent
/// forever.
fn require_storable_body(length: usize, limit: usize) -> Result<(), RuntimeError> {
    if length > limit {
        return Err(RuntimeError::new(
            RuntimeErrorCode::SizeRejected,
            "the Item is larger than the Server can store",
        ));
    }
    Ok(())
}

pub(super) fn item_plaintext(draft: &ItemDraft) -> Result<String, serde_json::Error> {
    match draft {
        ItemDraft::Login(value) => secret_json(value),
        ItemDraft::SecureNote(value) => secret_json(value),
        ItemDraft::CreditCard(value) => secret_json(value),
        ItemDraft::Identity(value) => secret_json(value),
        ItemDraft::Authenticator(value) => secret_json(value),
    }
}

pub(super) fn server_item_category(category: crate::ItemCategory) -> ItemCategory {
    match category {
        crate::ItemCategory::Login => ItemCategory::Login,
        crate::ItemCategory::SecureNote => ItemCategory::SecureNote,
        crate::ItemCategory::CreditCard => ItemCategory::CreditCard,
        crate::ItemCategory::Identity => ItemCategory::Identity,
        crate::ItemCategory::Authenticator => ItemCategory::Totp,
    }
}

fn content_type(value: &str) -> HttpHeader {
    HttpHeader {
        name: "Content-Type".into(),
        value: value.into(),
    }
}

fn operation_serialization_error() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::InvariantViolation,
        "Item Operation request body could not be serialized",
    )
}

/// Spells a Device instant the way the Server spells its own dates, so one list can sort both.
pub(super) fn rfc3339(now_ms: u64) -> Result<String, RuntimeError> {
    let nanoseconds = i128::from(now_ms) * 1_000_000;
    time::OffsetDateTime::from_unix_timestamp_nanos(nanoseconds)
        .ok()
        .and_then(|instant| {
            instant
                .format(&time::format_description::well_known::Rfc3339)
                .ok()
        })
        .ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::InvariantViolation,
                "the Device clock is outside the supported range",
            )
        })
}
