//! Bringing an Account up to date: a refresh fetches everything, a catch-up the changes since then.
//!
//! Only the worker does this. While it waits for an answer, other tabs and the person go on, so each
//! change here first looks whether it still builds on what was there when the first request went out.
use super::changes::AccountScope;
use super::confirmed_keys::confirm_keys;
use super::failure::{end_of_session, react, About, Reaction};
use super::item_content::{open_sealed_item, SealedItem};
use super::vault_key::{unwrap_vault_key, VaultKeyMaterial};
use super::worker::Link;
use super::*;
use crate::{
    auth_http::Failure,
    replica::{
        AuthorityAttachmentRecord, AuthorityItemRecord, AuthorityVaultRecord, AuthorityVaultRole,
        AuthorityVaultType, FormerMemberRecord, SyncCursor, VaultMember,
    },
    server_contract::{
        BootstrapAttachmentResponse, BootstrapItemResponse, BootstrapItemsResponse,
        BootstrapVaultSummary, FormerVaultMember, SyncChangesResponse, SyncCursorResponse,
        SyncEntityType, SyncEventType, VaultMemberResponse, VaultRole, VaultType,
    },
};
use std::collections::BTreeMap;

const MAX_BOOTSTRAP_PAGES: usize = 4_096;

/// Everything the Server has for this Account, read in pages that belong together.
struct Refresh {
    vaults: Vec<AuthorityVaultRecord>,
    items: Vec<AuthorityItemRecord>,
    cursor: SyncCursor,
}

/// How far one step brought the Account.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Fetched {
    Everything,
    /// A part is stored, and there may be more.
    Page,
    /// The Server or another tab was faster, or everything has to be fetched as a whole.
    StartAgain,
    /// The Server names a change and cannot say what the Item looks like now.
    WithoutItem(Failure),
}

/// What one Item looks like on the Server now.
pub(super) enum FetchedItem {
    Here(Box<AuthorityItemRecord>),
    Gone,
    /// The answer does not fit what is here, so only a refresh can tell.
    Unusable,
}

impl Runtime {
    /// One step towards what the Server has now.
    pub(super) async fn fetch(&self, link: &Link<'_>) -> Result<Fetched, Failure> {
        let before = self.require_snapshot(&link.scope.account_id)?;
        if before.needs_refresh {
            return self.refresh(link, &before).await;
        }
        match self.catch_up(link, &before).await {
            Err(failure) if react(&failure, About::Changes) == Reaction::Refetch => {
                self.change_account(&link.scope, |state| {
                    state.needs_refresh = true;
                    Ok(())
                })
                .await?;
                Ok(Fetched::StartAgain)
            }
            step => step,
        }
    }

    /// Fetches everything again and replaces what is here in one step. Until then the old Vaults
    /// and Items stay readable and writable.
    async fn refresh(&self, link: &Link<'_>, before: &AccountState) -> Result<Fetched, Failure> {
        let refresh = self.fetch_everything(link).await?;
        // Read after the pages: a change of the policy that they do not cover is a later event.
        let policy = self.read_travel_policy(link).await;
        if let Err(failure) = &policy {
            // The previous policy stays in force until a later refresh can read it.
            if before.travel_policy.is_none() || end_of_session(failure).is_some() {
                return Err(failure.clone());
            }
        }
        // The key of a Vault may be newer than its Items here, or the other way round. Without an
        // event about a Vault both belong together, and an Item that does not open never will.
        let later = self.fetch_changes(link, &refresh.cursor).await?;
        let is_outdated = later.requires_full_refresh
            || concerns_vaults(&later)
            || later.events.iter().any(changes_the_policy);
        if is_outdated {
            return Ok(Fetched::StartAgain);
        }
        let account_id = &link.scope.account_id;
        let session = self.opened(account_id);
        let keys = session.as_ref().map(|session| &session.keys);
        let is_stored = self
            .change_account(&link.scope, |state| {
                if state.cursor != before.cursor
                    || state.travel_policy != before.travel_policy
                    || !state.needs_refresh
                {
                    return Ok(false);
                }
                if let Ok(policy) = &policy {
                    state.apply_travel_policy(policy.clone());
                }
                let mut vaults = refresh.vaults.clone();
                let mut items = refresh.items.clone();
                // The pages may be older than the policy.
                vaults.retain(|vault| state.stays(&vault.id));
                items.retain(|item| state.stays(&item.vault_id));
                let waits_for_unlock = confirm_keys(state, &mut vaults, &mut items, keys);
                state.replace_cache(vaults, items, refresh.cursor.clone());
                self.seal_waiting_work_again(state, keys);
                self.settle_equal_versions(state, keys);
                for operation in before.waiting().filter(|operation| operation.applied) {
                    state.end_applied(&operation.operation_id);
                }
                // These pages are older than what was applied since the first of them.
                let is_behind = state.waiting().any(|operation| operation.applied);
                state.needs_refresh = waits_for_unlock || policy.is_err() || is_behind;
                Ok(true)
            })
            .await?;
        if !is_stored {
            return Ok(Fetched::StartAgain);
        }
        policy.map(|_| Fetched::Page)
    }

    async fn fetch_everything(&self, link: &Link<'_>) -> Result<Refresh, Failure> {
        let mut refresh = Refresh {
            vaults: Vec::new(),
            items: Vec::new(),
            cursor: SyncCursor::Cold,
        };
        for phase in ["vaults", "items"] {
            let mut next: Option<String> = None;
            for page_number in 1.. {
                let is_captured = refresh.cursor != SyncCursor::Cold;
                let token = self.token(link).await?;
                let page = link
                    .http
                    .bootstrap_page(
                        &token,
                        phase,
                        next.as_deref(),
                        since(&refresh.cursor),
                        is_captured,
                        link.cancellation.clone(),
                    )
                    .await?;
                let page = read_page(page).ok_or(Failure::NoAnswer)?;
                let belongs = page.phase == phase
                    && (!is_captured || page.watermark == refresh.cursor)
                    && page_number <= MAX_BOOTSTRAP_PAGES;
                if !belongs {
                    return Err(Failure::NoAnswer);
                }
                refresh.cursor = page.watermark;
                refresh.vaults.extend(page.vaults);
                refresh.items.extend(page.items);
                if !page.has_more {
                    break;
                }
                let following = page.next_cursor.filter(|cursor| !cursor.is_empty());
                if following.is_none() || following == next {
                    return Err(Failure::NoAnswer);
                }
                next = following;
            }
        }
        Ok(refresh)
    }

    async fn fetch_changes(
        &self,
        link: &Link<'_>,
        cursor: &SyncCursor,
    ) -> Result<SyncChangesResponse, Failure> {
        let token = self.token(link).await?;
        link.http
            .sync_changes(&token, since(cursor), link.cancellation.clone())
            .await
    }

    /// Applies one page of changes in one step with its Cursor.
    async fn catch_up(&self, link: &Link<'_>, before: &AccountState) -> Result<Fetched, Failure> {
        let account_id = &link.scope.account_id;
        let changes = self.fetch_changes(link, &before.cursor).await?;
        if changes.requires_full_refresh || concerns_vaults(&changes) {
            self.require_authority_refresh(account_id).await?;
            return Ok(Fetched::StartAgain);
        }
        if changes.events.is_empty() && !changes.has_more {
            return Ok(Fetched::Everything);
        }
        let next = captured_watermark(changes.cursor.as_ref());
        if next == before.cursor || next == SyncCursor::CapturedEmpty {
            // It says that there is more, and not where.
            return Err(Failure::NoAnswer);
        }
        let policy = if changes.events.iter().any(changes_the_policy) {
            Some(self.read_travel_policy(link).await)
        } else {
            None
        };
        if let Some(Err(failure)) = &policy {
            if end_of_session(failure).is_some() {
                return Err(failure.clone());
            }
        }
        let mut fetched = BTreeMap::new();
        for event in &changes.events {
            if event.entity_type == SyncEntityType::Item && !fetched.contains_key(&event.entity_id)
            {
                let item = match self.fetch_item(link, &event.entity_id).await {
                    Err(failure) if is_trouble_with(&failure) => {
                        return Ok(Fetched::WithoutItem(failure));
                    }
                    item => item?,
                };
                fetched.insert(event.entity_id.clone(), item);
            }
        }
        let session = self.opened(account_id);
        let keys = session.as_ref().map(|session| &session.keys);
        let now_ms = self.now();
        let is_complete = self
            .change_account(&link.scope, |state| {
                // An Item that changed here meanwhile may be newer than the fetched one. The Cursor
                // must not go past it, or nobody would ever look again.
                if state.cursor != before.cursor
                    || fetched.keys().any(|id| state.item(id) != before.item(id))
                {
                    return Ok(false);
                }
                match &policy {
                    Some(Ok(policy)) => state.apply_travel_policy(policy.clone()),
                    // The previous one stays in force until a refresh can read it.
                    Some(Err(_)) => state.needs_refresh = true,
                    None => {}
                }
                for (item_id, item) in &fetched {
                    take_item(state, keys, item_id, item);
                }
                self.settle_equal_versions(state, keys);
                state.cursor = next.clone();
                let is_complete = !changes.has_more && !state.needs_refresh;
                if is_complete {
                    state.complete_at_ms = Some(now_ms);
                }
                Ok(is_complete)
            })
            .await?;
        Ok(if is_complete {
            Fetched::Everything
        } else {
            Fetched::Page
        })
    }

    pub(super) async fn fetch_item(
        &self,
        link: &Link<'_>,
        item_id: &str,
    ) -> Result<FetchedItem, Failure> {
        let token = self.token(link).await?;
        let answer = link
            .http
            .fetch_item_with_files(&token, item_id, link.cancellation.clone())
            .await;
        match answer {
            Ok(item) => {
                let is_asked_for = item.id == item_id
                    && item.attachments.iter().all(|file| file.item_id == item_id);
                Ok(if is_asked_for {
                    FetchedItem::Here(Box::new(authority_item_from_bootstrap(&item)))
                } else {
                    FetchedItem::Unusable
                })
            }
            Err(failure) if react(&failure, About::Item) == Reaction::Refetch => {
                let is_gone = matches!(failure, Failure::Refused { status: 404, .. });
                Ok(if is_gone {
                    FetchedItem::Gone
                } else {
                    FetchedItem::Unusable
                })
            }
            Err(failure) => Err(failure),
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
        self.wake_workers();
        Ok(())
    }

    pub(super) fn require_snapshot(
        &self,
        account_id: &AccountId,
    ) -> Result<Arc<AccountState>, RuntimeError> {
        self.replica.snapshot(account_id).ok_or_else(|| {
            RuntimeError::new(RuntimeErrorCode::AccountMissing, "account is not installed")
        })
    }

    /// The Server work of the Account rests from now on. The worker gives up what has to go.
    pub(super) fn note_end_of_session(&self, account_id: &AccountId, reason: AccountWaitingReason) {
        let mut access = self.access();
        let known = &mut access.account(account_id).waiting_reason;
        if known.replace(reason) != Some(reason) {
            access.touch();
            self.publish_in(&mut access);
            drop(access);
            self.wake_workers();
        }
    }
}

/// Whether the Server could not answer for one Item, as opposed to an ended Session or this Device.
fn is_trouble_with(item: &Failure) -> bool {
    matches!(item, Failure::NoAnswer | Failure::Refused { .. })
        && react(item, About::Item) == Reaction::Retry
}

fn since(cursor: &SyncCursor) -> Option<&str> {
    match cursor {
        SyncCursor::CapturedValue { id } => Some(id),
        SyncCursor::Cold | SyncCursor::CapturedEmpty => None,
    }
}

fn changes_the_policy(event: &crate::server_contract::SyncEventResponse) -> bool {
    event.r#type == SyncEventType::TravelModeUpdated
}

/// Whether the Vaults and Items have to be fetched as a whole.
fn concerns_vaults(changes: &SyncChangesResponse) -> bool {
    changes.events.iter().any(|event| {
        !matches!(
            event.entity_type,
            SyncEntityType::Item | SyncEntityType::Operation
        ) && !changes_the_policy(event)
    })
}

/// Follows what the Server says about one Item now.
///
/// A Vault that is unknown here, or an Item that does not open, means that the Vaults here are
/// outdated. A refresh brings both together. Until then nothing changes here, because the refresh
/// compares the Items this Device had. It says nothing about the health of the Account.
///
/// Answers whether this Device now has what the Server says. Otherwise a refresh has to bring it.
pub(super) fn take_item(
    state: &mut AccountState,
    material: Option<&VaultKeyMaterial>,
    item_id: &str,
    fetched: &FetchedItem,
) -> bool {
    let item = match fetched {
        FetchedItem::Here(item) => item,
        FetchedItem::Gone => {
            state.items.remove(item_id);
            return true;
        }
        FetchedItem::Unusable => {
            state.needs_refresh = true;
            return false;
        }
    };
    if !state.stays(&item.vault_id) {
        state.items.remove(item_id);
        return true;
    }
    let Some(vault) = state.vault(&item.vault_id) else {
        state.items.remove(item_id);
        state.needs_refresh = true;
        return false;
    };
    let Some(material) = material else {
        // A locked Account keeps what it has, because the next unlock may need it as a proof.
        state.needs_refresh = true;
        return false;
    };
    let opens = unwrap_vault_key(vault, &state.user_id, material)
        .and_then(|key| open_sealed_item(&key, &SealedItem::from_authority(item)))
        .is_ok();
    if opens {
        state.put_item(item.as_ref().clone());
    } else {
        state.needs_refresh = true;
    }
    opens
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

/// `None` when it says something that cannot be.
fn read_page(page: BootstrapItemsResponse) -> Option<Page> {
    Some(match page {
        BootstrapItemsResponse::Vaults {
            has_more,
            next_cursor,
            sync_cursor,
            vaults,
        } => {
            let vaults = vaults.iter().map(authority_vault).collect::<Result<_, _>>();
            Page {
                phase: "vaults",
                has_more,
                next_cursor,
                watermark: captured_watermark(sync_cursor.as_ref()),
                vaults: vaults.ok()?,
                items: Vec::new(),
            }
        }
        BootstrapItemsResponse::Items {
            has_more,
            items,
            next_cursor,
            sync_cursor,
        } => Page {
            phase: "items",
            has_more,
            next_cursor,
            watermark: captured_watermark(sync_cursor.as_ref()),
            vaults: Vec::new(),
            items: items.iter().map(authority_item_from_bootstrap).collect(),
        },
    })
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
        short_form: vault.short_form.clone(),
        color: vault.color.clone(),
        encrypted_vault_key: vault.encrypted_vault_key.clone(),
        key_version: vault.key_version,
        key_rotation_due: vault.key_rotation_due,
        role: vault_role(&vault.role),
        members: vault.members.iter().map(vault_member).collect(),
        former_members: vault.former_members.iter().map(former_member).collect(),
    })
}

fn vault_member(member: &VaultMemberResponse) -> VaultMember {
    VaultMember {
        user_id: member.user_id.clone(),
        name: member.name.clone(),
        email: member.email.clone(),
        role: vault_role(&member.role),
    }
}

fn former_member(former: &FormerVaultMember) -> FormerMemberRecord {
    FormerMemberRecord {
        user_id: former.user_id.clone(),
        name: former.name.clone(),
        access_ended_at: former.access_ended_at.clone(),
    }
}

fn vault_role(role: &VaultRole) -> AuthorityVaultRole {
    match role {
        VaultRole::Owner => AuthorityVaultRole::Owner,
        VaultRole::Admin => AuthorityVaultRole::Admin,
        VaultRole::Member => AuthorityVaultRole::Member,
        VaultRole::ReadOnly => AuthorityVaultRole::ReadOnly,
    }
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
        in_vault_since: item.in_vault_since.clone(),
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
