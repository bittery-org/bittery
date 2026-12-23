//! Bringing an Account up to date: a refresh fetches everything, a catch-up the changes since then.
use super::changes::AccountScope;
use super::confirmed_keys::confirm_keys;
use super::item_content::{open_sealed_item, SealedItem};
use super::outcome::OutcomeResolutionAuthBudget;
use super::vault_key::{unwrap_vault_key, VaultKeyMaterial};
use super::*;
use crate::{
    auth_http::{AuthenticatedOutcome, CurrentAuthority},
    authentication_installation::parse_session_expiry_ms,
    platform_storage::CurrentSessionDocument,
    replica::{
        AuthorityAttachmentRecord, AuthorityItemRecord, AuthorityVaultRecord, AuthorityVaultRole,
        AuthorityVaultType, SyncCursor,
    },
    server_contract::{
        BootstrapAttachmentResponse, BootstrapItemResponse, BootstrapItemsResponse,
        BootstrapVaultSummary, SyncCursorResponse, SyncEntityType, SyncEventType, VaultRole,
        VaultType,
    },
};

const MAX_BOOTSTRAP_PAGES: usize = 4_096;

/// How often one pass may start over before it waits for the next attempt.
const MAX_REFRESHES: usize = 3;

/// Everything the Server has for this Account, read in pages that belong together.
struct Refresh {
    vaults: Vec<AuthorityVaultRecord>,
    items: Vec<AuthorityItemRecord>,
    cursor: SyncCursor,
}

/// What one Item looks like on the Server now.
pub(super) type FetchedItem = CurrentAuthority<AuthorityItemRecord>;

enum CatchUp {
    Complete,
    /// The Vaults and Items have to be fetched as a whole.
    NeedsRefresh,
    /// The Server gave no usable answer. A later attempt goes on from here.
    Later,
}

impl Runtime {
    pub(crate) async fn bootstrap_account(
        &self,
        account_id: &AccountId,
        cancellation: RequestCancellation,
    ) -> Result<(), RuntimeError> {
        let auth_config = self.auth_client_config.clone().ok_or_else(|| {
            RuntimeError::new(
                RuntimeErrorCode::AuthenticationUnavailable,
                "authentication is not configured for this Runtime",
            )
        })?;
        let execution_lock = self.account_execution_lock(account_id)?;
        let _execution_guard = execution_lock.lock().await;
        self.ensure_open()?;
        let incarnation = self.require_snapshot(account_id)?.incarnation.clone();
        let required =
            |message| RuntimeError::new(RuntimeErrorCode::AuthenticationRequired, message);
        let metadata = self
            .platform_storage
            .load_account_metadata(account_id, &incarnation)
            .await?
            .ok_or_else(|| required("Account metadata is missing"))?;
        let session = self
            .effective_session(account_id, &incarnation)
            .await?
            .ok_or_else(|| required("Current Session is missing"))?;
        let http = AuthHttpClient::new(
            &self.http_transport,
            &metadata.normalized_server_url,
            metadata.insecure_transport_confirmed,
            auth_config,
        )?;
        let result = self
            .run_bootstrap(account_id, &http, session, cancellation)
            .await;
        if matches!(&result, Err(error) if error.code == RuntimeErrorCode::AuthenticationRequired) {
            self.mark_reauthentication_required(account_id);
        }
        result.map(|_| ())
    }

    /// Brings the Account up to date and answers whether it is. The caller holds Account execution.
    pub(super) async fn run_bootstrap(
        &self,
        account_id: &AccountId,
        http: &AuthHttpClient<'_>,
        mut session: CurrentSessionDocument,
        cancellation: RequestCancellation,
    ) -> Result<bool, RuntimeError> {
        let mut renewal = OutcomeResolutionAuthBudget::default();
        let scope = AccountScope::from(&self.require_snapshot(account_id)?);
        let mut refreshes = 0;
        loop {
            if self.require_snapshot(account_id)?.needs_refresh {
                refreshes += 1;
                if refreshes > MAX_REFRESHES
                    || !self
                        .refresh(&scope, http, &mut session, &cancellation, &mut renewal)
                        .await?
                {
                    return Ok(false);
                }
            }
            match self
                .catch_up(&scope, http, &mut session, &cancellation, &mut renewal)
                .await?
            {
                CatchUp::NeedsRefresh => {}
                CatchUp::Complete => return Ok(true),
                CatchUp::Later => return Ok(false),
            }
        }
    }

    /// Fetches everything again and replaces what is here in one step. Until then the old Vaults
    /// and Items stay readable and writable. Answers whether nothing is left to refresh.
    async fn refresh(
        &self,
        scope: &AccountScope,
        http: &AuthHttpClient<'_>,
        session: &mut CurrentSessionDocument,
        cancellation: &RequestCancellation,
        renewal: &mut OutcomeResolutionAuthBudget,
    ) -> Result<bool, RuntimeError> {
        let account_id = &scope.account_id;
        let refresh = self
            .fetch_everything(account_id, http, session, cancellation, renewal)
            .await?;
        // Read after the pages: a change of the policy that they do not cover is a later event.
        let policy = match self
            .read_travel_policy(account_id, http, session, cancellation.clone(), renewal)
            .await
        {
            Ok(policy) => Some(policy),
            // The previous policy stays in force until a later refresh can read it.
            Err(error)
                if error.code != RuntimeErrorCode::AuthenticationRequired
                    && self.require_snapshot(account_id)?.travel_policy.is_some() =>
            {
                None
            }
            Err(error) => return Err(error),
        };
        let material = self.copy_live_vault_key_material(account_id, &scope.incarnation);
        self.change_account(scope, |state| {
            if let Some(policy) = &policy {
                state.apply_travel_policy(policy.clone());
            }
            let hidden = state.hidden_vault_ids();
            let mut vaults = refresh.vaults.clone();
            let mut items = refresh.items.clone();
            vaults.retain(|vault| !hidden.contains(&vault.id));
            items.retain(|item| !hidden.contains(&item.vault_id));
            let waits_for_unlock = confirm_keys(state, &mut vaults, &mut items, material.as_ref());
            state.replace_cache(vaults, items, refresh.cursor.clone());
            state.needs_refresh = waits_for_unlock || policy.is_none();
            self.seal_waiting_work_again(state, material.as_ref());
            Ok(())
        })
        .await?;
        self.wake_dispatch();
        Ok(!self.require_snapshot(account_id)?.needs_refresh)
    }

    async fn fetch_everything(
        &self,
        account_id: &AccountId,
        http: &AuthHttpClient<'_>,
        session: &mut CurrentSessionDocument,
        cancellation: &RequestCancellation,
        renewal: &mut OutcomeResolutionAuthBudget,
    ) -> Result<Refresh, RuntimeError> {
        let mut refresh = Refresh {
            vaults: Vec::new(),
            items: Vec::new(),
            cursor: SyncCursor::Cold,
        };
        for phase in ["vaults", "items"] {
            let mut next = None;
            let mut pages = 0;
            loop {
                pages += 1;
                if pages > MAX_BOOTSTRAP_PAGES {
                    return Err(sync_failure("a refresh exceeded the page bound"));
                }
                let pinned = match &refresh.cursor {
                    SyncCursor::CapturedValue { id } => Some(id.clone()),
                    _ => None,
                };
                let is_captured = refresh.cursor != SyncCursor::Cold;
                let page = self
                    .with_renewal(account_id, http, session, renewal, |token| {
                        let (next, pinned) = (next.clone(), pinned.clone());
                        async move {
                            let cursors = (next.as_deref(), pinned.as_deref());
                            let (next, pinned) = cursors;
                            let cancellation = cancellation.clone();
                            http.bootstrap_page(
                                &token,
                                phase,
                                next,
                                pinned,
                                is_captured,
                                cancellation,
                            )
                            .await
                        }
                    })
                    .await?
                    .ok_or_else(|| sync_unavailable("the Server did not answer a refresh"))?;
                let page = read_page(&page.value)?;
                if page.phase != phase || (is_captured && page.watermark != refresh.cursor) {
                    return Err(sync_failure(
                        "the pages of a refresh do not belong together",
                    ));
                }
                refresh.cursor = page.watermark;
                refresh.vaults.extend(page.vaults);
                refresh.items.extend(page.items);
                if !page.has_more {
                    break;
                }
                let following = page.next_cursor.filter(|cursor| !cursor.is_empty());
                if following.is_none() || following == next {
                    return Err(sync_failure("a page of a refresh names no next one"));
                }
                next = following;
            }
        }
        Ok(refresh)
    }

    /// Applies one page of changes after the other, each in one step with its Cursor.
    async fn catch_up(
        &self,
        scope: &AccountScope,
        http: &AuthHttpClient<'_>,
        session: &mut CurrentSessionDocument,
        cancellation: &RequestCancellation,
        renewal: &mut OutcomeResolutionAuthBudget,
    ) -> Result<CatchUp, RuntimeError> {
        let account_id = &scope.account_id;
        loop {
            let before = self.require_snapshot(account_id)?;
            if before.needs_refresh {
                return Ok(CatchUp::NeedsRefresh);
            }
            let since = match &before.cursor {
                SyncCursor::CapturedValue { id } => Some(id.clone()),
                _ => None,
            };
            let Some(changes) = self
                .with_renewal(account_id, http, session, renewal, |token| {
                    let since = since.clone();
                    async move {
                        http.sync_changes(&token, since.as_deref(), cancellation.clone())
                            .await
                    }
                })
                .await?
            else {
                return Ok(CatchUp::Later);
            };
            if changes
                .events
                .iter()
                .any(|event| event.r#type == SyncEventType::TravelModeUpdated)
            {
                match self
                    .read_travel_policy(account_id, http, session, cancellation.clone(), renewal)
                    .await
                {
                    Ok(policy) => drop(self.apply_travel_policy(scope, &policy).await?),
                    Err(error) if error.code == RuntimeErrorCode::AuthenticationRequired => {
                        return Err(error);
                    }
                    Err(_) => self.require_authority_refresh(account_id).await?,
                }
            }
            let concerns_vaults = changes.events.iter().any(|event| {
                !matches!(
                    event.entity_type,
                    SyncEntityType::Item | SyncEntityType::Operation
                ) && event.r#type != SyncEventType::TravelModeUpdated
            });
            if changes.requires_full_refresh || concerns_vaults {
                self.require_authority_refresh(account_id).await?;
                return Ok(CatchUp::NeedsRefresh);
            }
            if changes.events.is_empty() {
                return Ok(if changes.has_more {
                    CatchUp::Later
                } else {
                    CatchUp::Complete
                });
            }
            let next = changes
                .cursor
                .as_ref()
                .filter(|cursor| !cursor.id.is_empty() && Some(&cursor.id) != since.as_ref());
            let Some(next) = next else {
                return Ok(CatchUp::Later);
            };
            let next = captured_watermark(Some(next));
            let mut fetched = std::collections::BTreeMap::new();
            for event in &changes.events {
                if event.entity_type == SyncEntityType::Item
                    && !fetched.contains_key(&event.entity_id)
                {
                    let Some(item) = self
                        .fetch_item(account_id, http, session, renewal, &event.entity_id)
                        .await?
                    else {
                        return Ok(CatchUp::Later);
                    };
                    fetched.insert(event.entity_id.clone(), item);
                }
            }
            let resolved: Vec<_> = changes
                .events
                .iter()
                .filter(|event| event.entity_type == SyncEntityType::Operation)
                .map(|event| event.entity_id.as_str())
                .collect();
            let material = self.copy_live_vault_key_material(account_id, &scope.incarnation);
            self.change_account(scope, |state| {
                if state.cursor != before.cursor {
                    // Another tab was faster.
                    return Ok(());
                }
                for (item_id, item) in &fetched {
                    if state.item(item_id) == before.item(item_id) {
                        take_item(state, material.as_ref(), item_id, item);
                    }
                }
                for operation_id in &resolved {
                    // The Server has an answer, so there is nothing to wait for.
                    state.change_waiting(operation_id, |operation| {
                        operation.scheduling.not_before_ms = 0;
                    });
                }
                state.cursor = next.clone();
                Ok(())
            })
            .await?;
            if !resolved.is_empty() {
                self.wake_dispatch();
            }
            if !changes.has_more && !self.require_snapshot(account_id)?.needs_refresh {
                return Ok(CatchUp::Complete);
            }
        }
    }

    /// `None` when the Server gave no usable answer.
    pub(super) async fn fetch_item(
        &self,
        account_id: &AccountId,
        http: &AuthHttpClient<'_>,
        session: &mut CurrentSessionDocument,
        renewal: &mut OutcomeResolutionAuthBudget,
        item_id: &str,
    ) -> Result<Option<FetchedItem>, RuntimeError> {
        let item = self
            .with_renewal(account_id, http, session, renewal, |token| async move {
                http.fetch_item_authority(&token, item_id, RequestCancellation::new())
                    .await
            })
            .await?;
        Ok(match item {
            Some(CurrentAuthority::Present(item)) => {
                let is_asked_for = item.id == item_id
                    && item.attachments.iter().all(|file| file.item_id == item_id);
                is_asked_for
                    .then(|| CurrentAuthority::Present(authority_item_from_bootstrap(&item)))
            }
            Some(CurrentAuthority::Absent) => Some(CurrentAuthority::Absent),
            Some(CurrentAuthority::Unavailable) => Some(CurrentAuthority::Unavailable),
            None => None,
        })
    }

    /// Sends a request again after one renewal of the Session. `None` is no usable answer.
    pub(super) async fn with_renewal<T, Answer>(
        &self,
        account_id: &AccountId,
        http: &AuthHttpClient<'_>,
        session: &mut CurrentSessionDocument,
        renewal: &mut OutcomeResolutionAuthBudget,
        mut send: impl FnMut(crate::SecretString) -> Answer,
    ) -> Result<Option<T>, RuntimeError>
    where
        Answer: std::future::Future<Output = Result<AuthenticatedOutcome<T>, RuntimeError>>,
    {
        loop {
            match send(session.token.clone()).await? {
                AuthenticatedOutcome::Ok(value) => return Ok(Some(value)),
                AuthenticatedOutcome::Transient => return Ok(None),
                AuthenticatedOutcome::ReauthenticationRequired => {
                    if !renewal.consume_renewal() {
                        return Err(RuntimeError::new(
                            RuntimeErrorCode::AuthenticationRequired,
                            "Session is missing or expired",
                        ));
                    }
                    *session = self
                        .renew_session(account_id, session, http, RequestCancellation::new())
                        .await?;
                }
            }
        }
    }

    /// Everything here stays readable until the refresh has replaced it.
    pub(super) async fn require_authority_refresh(
        &self,
        account_id: &AccountId,
    ) -> Result<(), RuntimeError> {
        let scope = AccountScope::from(&self.require_snapshot(account_id)?);
        self.change_account(&scope, |state| {
            state.needs_refresh = true;
            Ok(())
        })
        .await?;
        self.live_sync_wake.notify_waiters();
        Ok(())
    }

    pub(super) async fn renew_session(
        &self,
        account_id: &AccountId,
        session: &CurrentSessionDocument,
        http: &AuthHttpClient<'_>,
        cancellation: RequestCancellation,
    ) -> Result<CurrentSessionDocument, RuntimeError> {
        let refreshed = self
            .request_session_refresh(session, http, cancellation)
            .await?;
        self.publish_session_refresh(account_id, session, refreshed)
            .await
    }

    pub(super) async fn request_session_refresh(
        &self,
        session: &CurrentSessionDocument,
        http: &AuthHttpClient<'_>,
        cancellation: RequestCancellation,
    ) -> Result<crate::server_contract::RefreshSessionResponse, RuntimeError> {
        match http
            .refresh_session(session.token.as_ref(), cancellation)
            .await?
        {
            AuthenticatedOutcome::Ok(refreshed) => Ok(refreshed),
            AuthenticatedOutcome::ReauthenticationRequired => Err(RuntimeError::new(
                RuntimeErrorCode::AuthenticationRequired,
                "Session is missing or expired",
            )),
            AuthenticatedOutcome::Transient => Err(sync_failure("Session refresh failed")),
        }
    }

    /// Caller holds Account execution and has checked its original source scope.
    pub(super) async fn publish_session_refresh(
        &self,
        account_id: &AccountId,
        session: &CurrentSessionDocument,
        refreshed: crate::server_contract::RefreshSessionResponse,
    ) -> Result<CurrentSessionDocument, RuntimeError> {
        let renewed = self
            .store_renewed_effective_session(session, refreshed)
            .await?;
        self.note_session_available(account_id);
        Ok(renewed)
    }

    pub(super) async fn store_renewed_session(
        &self,
        session: &CurrentSessionDocument,
        refreshed: crate::server_contract::RefreshSessionResponse,
    ) -> Result<CurrentSessionDocument, RuntimeError> {
        let renewed = Self::prepare_renewed_session(session, refreshed)?;
        self.replace_independent_session(session, renewed).await
    }

    /// Replace an exact independent Session while the caller holds Account execution.
    /// A refresh response prepared before Vault-key pruning cannot restore the older document.
    pub(super) async fn replace_independent_session(
        &self,
        expected: &CurrentSessionDocument,
        replacement: CurrentSessionDocument,
    ) -> Result<CurrentSessionDocument, RuntimeError> {
        self.ensure_not_closed()?;
        if expected.provenance != crate::platform_storage::SessionProvenance::Independent
            || replacement.provenance != expected.provenance
            || replacement.account_id != expected.account_id
            || replacement.incarnation != expected.incarnation
            || !self
                .replica
                .snapshot(&expected.account_id)
                .is_some_and(|snapshot| snapshot.incarnation == expected.incarnation)
            || self
                .platform_storage
                .load_current_session(&expected.account_id, &expected.incarnation)
                .await?
                .as_ref()
                != Some(expected)
        {
            return Err(RuntimeError::new(
                RuntimeErrorCode::Cancelled,
                "Session changed before guarded replacement",
            ));
        }
        // Owner close registers intent before waiting for Account execution. A primitive read
        // may have been held across that intent even though this caller still owns execution.
        self.ensure_not_closed()?;
        self.platform_storage
            .store_current_session(&replacement)
            .await?;
        Ok(replacement)
    }

    pub(super) fn prepare_renewed_session(
        session: &CurrentSessionDocument,
        refreshed: crate::server_contract::RefreshSessionResponse,
    ) -> Result<CurrentSessionDocument, RuntimeError> {
        let expires_at_ms = parse_session_expiry_ms(&refreshed.expires_at)?;
        let mut renewed = CurrentSessionDocument::new(
            session.account_id.clone(),
            session.incarnation.clone(),
            refreshed.token,
            Some(refreshed.session_id),
            expires_at_ms,
            Some(expires_at_ms),
            session.encrypted_private_key.clone(),
        )?;
        renewed.provenance = session.provenance.clone();
        Ok(renewed)
    }

    pub(super) fn require_snapshot(
        &self,
        account_id: &AccountId,
    ) -> Result<Arc<AccountState>, RuntimeError> {
        self.replica.snapshot(account_id).ok_or_else(|| {
            RuntimeError::new(RuntimeErrorCode::AccountMissing, "account is not installed")
        })
    }

    pub(super) fn mark_reauthentication_required(&self, account_id: &AccountId) {
        let previous = self
            .waiting_reasons
            .lock()
            .expect("waiting reason lock poisoned")
            .insert(
                account_id.clone(),
                AccountWaitingReason::ReauthenticationRequired,
            );
        if previous == Some(AccountWaitingReason::ReauthenticationRequired) {
            return;
        }
        self.device_revision.fetch_add(1, Ordering::SeqCst);
        self.publish_all_unless_closed();
    }

    pub(super) fn clear_waiting_reason(&self, account_id: &AccountId) {
        self.waiting_reasons
            .lock()
            .expect("waiting reason lock poisoned")
            .remove(account_id);
    }
}

/// Follows what the Server says about one Item now.
///
/// A Vault that is unknown here, or an Item that does not open, means that the Vaults here are
/// outdated. A refresh brings both together, and until then the Item stays as it was, because the
/// refresh compares it. It says nothing about the health of the Account.
pub(super) fn take_item(
    state: &mut AccountState,
    material: Option<&VaultKeyMaterial>,
    item_id: &str,
    fetched: &FetchedItem,
) {
    let CurrentAuthority::Present(item) = fetched else {
        state.items.remove(item_id);
        return;
    };
    if state.hidden_vault_ids().contains(&item.vault_id) {
        state.items.remove(item_id);
        return;
    }
    let Some(vault) = state.vault(&item.vault_id) else {
        state.items.remove(item_id);
        state.needs_refresh = true;
        return;
    };
    let Some(material) = material else {
        // A locked Account keeps what it has, because the next unlock may need it as a proof.
        state.needs_refresh = true;
        return;
    };
    let opens = unwrap_vault_key(vault, &state.user_id, material)
        .map(Zeroizing::new)
        .and_then(|key| open_sealed_item(&key, &SealedItem::from_authority(item)))
        .is_ok();
    state.needs_refresh |= !opens;
    if opens || state.item(item_id).is_none() {
        state.put_item(item.clone());
    }
}

fn captured_watermark(cursor: Option<&SyncCursorResponse>) -> SyncCursor {
    match cursor {
        Some(cursor) if !cursor.id.is_empty() => SyncCursor::CapturedValue {
            id: cursor.id.clone(),
        },
        _ => SyncCursor::CapturedEmpty,
    }
}

struct Page {
    phase: &'static str,
    has_more: bool,
    next_cursor: Option<String>,
    watermark: SyncCursor,
    vaults: Vec<AuthorityVaultRecord>,
    items: Vec<AuthorityItemRecord>,
}

fn read_page(page: &BootstrapItemsResponse) -> Result<Page, RuntimeError> {
    match page {
        BootstrapItemsResponse::Vaults {
            has_more,
            next_cursor,
            sync_cursor,
            vaults,
        } => {
            let vaults = vaults
                .iter()
                .map(authority_vault)
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Page {
                phase: "vaults",
                has_more: *has_more,
                next_cursor: next_cursor.clone(),
                watermark: captured_watermark(sync_cursor.as_ref()),
                vaults,
                items: Vec::new(),
            })
        }
        BootstrapItemsResponse::Items {
            has_more,
            items,
            next_cursor,
            sync_cursor,
        } => Ok(Page {
            phase: "items",
            has_more: *has_more,
            next_cursor: next_cursor.clone(),
            watermark: captured_watermark(sync_cursor.as_ref()),
            vaults: Vec::new(),
            items: items.iter().map(authority_item_from_bootstrap).collect(),
        }),
    }
}

fn authority_vault(vault: &BootstrapVaultSummary) -> Result<AuthorityVaultRecord, RuntimeError> {
    if vault.key_version <= 0 {
        return Err(RuntimeError::new(
            RuntimeErrorCode::VersionEvidenceUnavailable,
            "the Server named no key version of a Vault",
        ));
    }
    Ok(AuthorityVaultRecord {
        id: vault.id.clone(),
        name: vault.name.clone(),
        vault_type: match vault.vault_type {
            VaultType::Personal => AuthorityVaultType::Personal,
            VaultType::Team => AuthorityVaultType::Team,
        },
        icon: vault.icon.clone(),
        image_url: vault.image_url.clone(),
        encrypted_vault_key: vault.encrypted_vault_key.clone(),
        key_version: vault.key_version,
        key_rotation_due: vault.key_rotation_due,
        role: match vault.role {
            VaultRole::Owner => AuthorityVaultRole::Owner,
            VaultRole::Admin => AuthorityVaultRole::Admin,
            VaultRole::Member => AuthorityVaultRole::Member,
            VaultRole::ReadOnly => AuthorityVaultRole::ReadOnly,
        },
    })
}

pub(super) fn authority_item_from_bootstrap(item: &BootstrapItemResponse) -> AuthorityItemRecord {
    AuthorityItemRecord {
        id: item.id.clone(),
        vault_id: item.vault_id.clone(),
        category: item.category.clone().into(),
        favorite: item.favorite,
        encrypted_data: item.encrypted_data.clone(),
        encryption_iv: item.encryption_iv.clone(),
        encryption_algorithm: item.encryption_algorithm.clone(),
        version: item.version,
        encryption_version: item.encryption_version,
        encrypted_by_user_id: item.encrypted_by_user_id.clone(),
        last_modified_by: item.last_modified_by.clone(),
        created_at: item.created_at.clone(),
        updated_at: item.updated_at.clone(),
        deleted_at: item.deleted_at.clone(),
        attachments: item
            .attachments
            .iter()
            .map(authority_attachment_from_bootstrap)
            .collect(),
    }
}

fn authority_attachment_from_bootstrap(
    attachment: &BootstrapAttachmentResponse,
) -> AuthorityAttachmentRecord {
    AuthorityAttachmentRecord {
        id: attachment.id.clone(),
        item_id: attachment.item_id.clone(),
        vault_id: attachment.vault_id.clone(),
        blob_vault_id: attachment.blob_vault_id.clone(),
        storage_key: attachment.storage_key.clone(),
        encrypted_name: attachment.encrypted_name.clone(),
        encryption_iv: attachment.encryption_iv.clone(),
        encryption_algorithm: attachment.encryption_algorithm.clone(),
        encrypted_attachment_key: attachment.encrypted_attachment_key.clone(),
        attachment_key_iv: attachment.attachment_key_iv.clone(),
        attachment_key_algorithm: attachment.attachment_key_algorithm.clone(),
        encrypted_content_type: attachment.encrypted_content_type.clone(),
        encrypted_content_type_iv: attachment.encrypted_content_type_iv.clone(),
        envelope_version: attachment.envelope_version,
        file_size: attachment.file_size,
        uploaded_by: attachment.uploaded_by.clone(),
        created_at: attachment.created_at.clone(),
    }
}

fn sync_failure(message: &'static str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::InvariantViolation, message)
}

fn sync_unavailable(message: &'static str) -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::RetryableTransport, message)
}
