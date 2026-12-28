//! Bringing an Account up to date: a refresh fetches everything, a catch-up the changes since then.
//!
//! Only the worker does this. While it waits for an answer, other tabs and the person go on, so each
//! change here first looks whether it still builds on what was there when the first request went out.
use super::changes::AccountScope;
use super::confirmed_keys::{confirm_keys, keep_as_they_are, note_opened_keys};
use super::failure::{end_of_session, react, About, Reaction};
use super::item_content::{open_sealed_item, SealedItem};
use super::vault_key::{seal_for_this_account, unwrap_vault_key, VaultKeyMaterial};
use super::worker::Link;
use super::*;
use crate::{
    auth_http::Failure,
    http_transport::HttpMethod,
    replica::{
        AuthorityAttachmentRecord, AuthorityItemRecord, AuthorityVaultRecord, AuthorityVaultRole,
        AuthorityVaultType, FormerMemberRecord, ImmutableHttpRequest, ItemOverlay, OperationKind,
        RejectionCode, ResourceRef, SealedUnder, SyncCursor, VaultMember,
    },
    server_contract::{
        BootstrapItemResponse, BootstrapItemsResponse, BootstrapVaultSummary, FormerVaultMember,
        SyncChangesResponse, SyncCursorResponse, SyncEntityType, SyncEventType,
        VaultAttachmentResponse, VaultMemberResponse, VaultRole, VaultType,
    },
};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

const MAX_BOOTSTRAP_PAGES: usize = 4_096;

const PHASES: [&str; 2] = ["vaults", "items"];

/// More of them in one page of changes take longer than everything in its few pages.
const MOST_SINGLE_ITEMS: usize = 40;

/// Everything the Server has for this Account, read in pages that belong together.
#[derive(Default)]
pub(super) struct Refresh {
    /// What was here before the first page was asked for. Everything of it was at the Server by then.
    before: Option<Arc<AccountState>>,
    /// Which of the phases is read, and after which row it goes on.
    phase: usize,
    next: Option<String>,
    vaults: Vec<AuthorityVaultRecord>,
    items: Vec<AuthorityItemRecord>,
    cursor: SyncCursor,
}

/// What the Server says about the time since this Device heard of the last change.
enum Meanwhile {
    /// It knows that change, and this names every Item that was deleted since and every Vault that is gone.
    Ended(HashMap<String, i128>),
    /// It was restored from a backup and has never had that change. Its whole log says when each of them ended.
    Restored(HashMap<String, i128>),
    /// It does not keep changes for so long. What it does not have was deleted.
    Unknown,
}

impl Meanwhile {
    /// Every deletion is a change of its own. So whatever is missing without one is lost.
    fn has_lost(&self, vault_id: &str, item_id: &str, written_at: &str) -> bool {
        let (ended, written_ms) = match self {
            Self::Ended(ended) => (ended, None),
            // Whoever wrote something after the end had the Vault again.
            Self::Restored(ended) => (ended, milliseconds(written_at)),
            Self::Unknown => return false,
        };
        let has_ended = |id: &str| ended.get(id).is_some_and(|at| Some(*at) >= written_ms);
        !has_ended(item_id) && !has_ended(vault_id)
    }
}

fn milliseconds(time: &str) -> Option<i128> {
    let time = OffsetDateTime::parse(time, &Rfc3339).ok()?;
    Some(time.unix_timestamp_nanos() / 1_000_000)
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
            return self.refresh(link).await;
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
    async fn refresh(&self, link: &Link<'_>) -> Result<Fetched, Failure> {
        let refresh = self.fetch_everything(link).await?;
        let before = refresh.before.as_ref().expect("a refresh knows its start");
        let meanwhile = self.ask_what_ended(link, before, &refresh).await?;
        // Read after the pages: a change of the policy that they do not cover is a later event.
        let policy = self.read_travel_policy(link).await;
        if let Err(failure) = &policy {
            // The previous policy stays in force until a later refresh can read it. But nobody can say of an
            // Item that is missing whether it only stays at home.
            if before.travel_policy.is_none()
                || end_of_session(failure).is_some()
                || !matches!(meanwhile, Meanwhile::Unknown)
            {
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
                let unproven = confirm_keys(state, &vaults, &items, keys);
                let fetched = (&vaults[..], &items[..], &meanwhile);
                if !keep_what_is_newer_here(state, before, fetched, &unproven.kept, keys) {
                    return Ok(false);
                }
                keep_as_they_are(state, &unproven, &mut vaults, &mut items, |item| {
                    meanwhile.has_lost(&item.vault_id, &item.id, &item.updated_at)
                });
                // What was confirmed since the first of these pages is still to come.
                let is_later = |id: &String| state.items.get(id) != before.items.get(id);
                state
                    .unread
                    .retain(|id| !before.unread.contains(id) || is_later(id));
                state.replace_cache(vaults, items, refresh.cursor.clone());
                note_opened_keys(state, keys);
                self.seal_waiting_work_again(state, keys);
                self.settle_equal_versions(state, keys);
                for operation in before.waiting().filter(|operation| operation.applied) {
                    // What the Server has lost since then is refused by now.
                    let now = state.operation(&operation.operation_id);
                    if now.is_some_and(|now| now.rejected.is_none()) {
                        state.end_applied(&operation.operation_id);
                    }
                }
                // These pages are older than what was applied since the first of them.
                let is_behind = state.waiting().any(|operation| operation.applied);
                state.needs_refresh = unproven.waits_for_unlock || policy.is_err() || is_behind;
                Ok(true)
            })
            .await?;
        if !is_stored {
            return Ok(Fetched::StartAgain);
        }
        policy.map(|_| Fetched::Page)
    }

    /// Asked only if the Server does not have something that is here, or has another content in the place of an own one.
    /// Usually somebody has changed that since. After a restore they may never have seen it.
    async fn ask_what_ended(
        &self,
        link: &Link<'_>,
        before: &AccountState,
        refresh: &Refresh,
    ) -> Result<Meanwhile, Failure> {
        let there = refresh.items.iter().map(|item| (item.id.as_str(), item));
        let there: HashMap<_, _> = there.collect();
        let is_the_same = |item: &AuthorityItemRecord| {
            there.get(item.id.as_str()).is_some_and(|now| {
                let is_own = item.encrypted_by_user_id == before.user_id;
                now.encrypted_data == item.encrypted_data
                    || now.version < item.version
                    || now.version > item.version && !is_own
            })
        };
        let is_missing = |work: &OperationRecord| match work.imported() {
            Some(body) => {
                let mut items = body.items.iter();
                items.any(|item| !there.contains_key(item.item_id.as_str()))
            }
            None => work.target.item_id().is_some_and(|id| {
                let own = work.overlay.as_ref().filter(|_| work.has_content());
                there.get(id).is_none_or(|now| {
                    own.is_some_and(|own| {
                        now.version > own.version && now.encrypted_data != own.encrypted_data
                    })
                })
            }),
        };
        let mut applied = before.waiting().filter(|work| work.applied);
        let has_everything = before.items.values().all(|item| is_the_same(item))
            && !applied.any(|it| is_missing(it));
        if has_everything || before.cursor == SyncCursor::Cold {
            return Ok(Meanwhile::Unknown);
        }
        let mut ended = HashMap::new();
        let mut cursor = before.cursor.clone();
        let mut was_restored = false;
        for _ in 0..MAX_BOOTSTRAP_PAGES {
            let changes = match self.fetch_changes(link, &cursor).await {
                Err(failure) if react(&failure, About::Changes) == Reaction::Refetch => {
                    return Ok(Meanwhile::Unknown);
                }
                changes => changes?,
            };
            if changes.requires_full_refresh {
                if was_restored {
                    // Its log was shortened a moment ago. The next attempt starts where it begins now.
                    return Err(Failure::NoAnswer);
                }
                if !changes.was_restored {
                    return Ok(Meanwhile::Unknown);
                }
                // Somebody may have ended something since the restore, and this place is before all of it.
                was_restored = true;
                cursor = place(&changes.cursor);
                continue;
            }
            let named = changes.events.into_iter().filter(|event| {
                event.entity_type == SyncEntityType::Item
                    || matches!(
                        event.r#type,
                        SyncEventType::VaultDeleted | SyncEventType::VaultAccessRevoked
                    )
            });
            ended.extend(named.map(|event| {
                let at = event.timestamp.parse().unwrap_or(i128::MAX);
                (event.entity_id, at)
            }));
            if !changes.has_more {
                // Somebody may have got a Vault back.
                for vault in &refresh.vaults {
                    ended.remove(&vault.id);
                }
                return Ok(match was_restored {
                    true => Meanwhile::Restored(ended),
                    false => Meanwhile::Ended(ended),
                });
            }
            cursor = place(&changes.cursor);
        }
        Err(Failure::NoAnswer)
    }

    async fn fetch_everything(&self, link: &Link<'_>) -> Result<Refresh, Failure> {
        let unfinished = || link.unfinished.lock().expect("refresh lock poisoned");
        let mut refresh = unfinished().take().unwrap_or_default();
        if refresh.before.is_none() {
            refresh.before = Some(self.require_snapshot(&link.scope.account_id)?);
        }
        let mut pages = 0;
        while let Some(phase) = PHASES.get(refresh.phase) {
            let page = self.fetch_page(link, phase, &refresh).await;
            let page = match page {
                Err(Failure::NoAnswer) => {
                    *unfinished() = Some(refresh);
                    return Err(Failure::NoAnswer);
                }
                page => read_page(page?, &link.http).ok_or(Failure::NoAnswer)?,
            };
            pages += 1;
            let is_first = refresh.cursor == SyncCursor::Cold;
            let is_same_moment = page.watermark == refresh.cursor;
            let belongs = page.phase == *phase
                && (is_first || is_same_moment)
                && pages <= MAX_BOOTSTRAP_PAGES;
            let following = page.next_cursor.filter(|cursor| !cursor.is_empty());
            if !belongs || (page.has_more && (following.is_none() || following == refresh.next)) {
                return Err(Failure::NoAnswer);
            }
            refresh.cursor = page.watermark;
            refresh.vaults.extend(page.vaults);
            refresh.items.extend(page.items);
            refresh.next = following.filter(|_| page.has_more);
            refresh.phase += usize::from(!page.has_more);
        }
        Ok(refresh)
    }

    async fn fetch_page(
        &self,
        link: &Link<'_>,
        phase: &str,
        after: &Refresh,
    ) -> Result<BootstrapItemsResponse, Failure> {
        let token = self.token(link).await?;
        let (next, cursor) = (after.next.as_deref(), since(&after.cursor));
        let cancellation = link.cancellation.clone();
        let page = link
            .http
            .bootstrap_page(&token, phase, next, cursor, cancellation);
        page.await
    }

    /// The Vaults alone, for a change that leaves their Items as they are.
    pub(super) async fn fetch_vaults(
        &self,
        link: &Link<'_>,
    ) -> Result<Vec<AuthorityVaultRecord>, Failure> {
        let mut read = Refresh::default();
        loop {
            let page = self.fetch_page(link, PHASES[0], &read).await?;
            let page = read_page(page, &link.http).ok_or(Failure::NoAnswer)?;
            read.vaults.extend(page.vaults);
            read.cursor = page.watermark;
            if !page.has_more {
                return Ok(read.vaults);
            }
            if page.phase != PHASES[0]
                || page.next_cursor.is_none()
                || page.next_cursor == read.next
            {
                return Err(Failure::NoAnswer);
            }
            read.next = page.next_cursor;
        }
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
        let starts_again = changes.requires_full_refresh || names_too_much(&changes);
        let vaults = match starts_again {
            false if concerns_vaults(&changes) => Some(self.fetch_vaults(link).await?),
            _ => None,
        };
        let has_other_vaults = vaults.as_ref().is_some_and(|it| !before.has_vaults(it));
        if starts_again || has_other_vaults {
            self.require_authority_refresh(account_id).await?;
            return Ok(Fetched::StartAgain);
        }
        if changes.events.is_empty() && !changes.has_more {
            if !before.unread.is_empty() {
                self.require_authority_refresh(account_id).await?;
                return Ok(Fetched::StartAgain);
            }
            return Ok(Fetched::Everything);
        }
        let next = place(&changes.cursor);
        if next == before.cursor {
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
                    || vaults.as_ref().is_some_and(|it| !state.has_vaults(it))
                {
                    return Ok(false);
                }
                if let Some(vaults) = &vaults {
                    state.replace_vaults(vaults.clone());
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
                for event in &changes.events {
                    state.unread.remove(&event.entity_id);
                }
                // What was confirmed while this answer was on its way is not missing in it.
                let is_missing = before.unread.iter().any(|id| state.unread.contains(id));
                state.needs_refresh |= is_missing && !changes.has_more;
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
        SyncCursor::Cold => None,
    }
}

fn changes_the_policy(event: &crate::server_contract::SyncEventResponse) -> bool {
    event.r#type == SyncEventType::TravelModeUpdated
}

/// Whether everything is here sooner than one Item after the other. An Import is one change of its Vault,
/// and no event names its Items, so even a small one brings everything.
fn names_too_much(changes: &SyncChangesResponse) -> bool {
    let events = changes.events.iter();
    let items = events.filter(|event| event.entity_type == SyncEntityType::Item);
    let items: HashSet<_> = items.map(|event| &event.entity_id).collect();
    let mut events = changes.events.iter();
    items.len() > MOST_SINGLE_ITEMS || events.any(|it| it.r#type == SyncEventType::ItemsImported)
}

/// Whether anything about a Vault itself changed, such as its name, its key or who is in it.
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
    let is_waiting = vault.offered_key.is_some();
    let opens = unwrap_vault_key(&vault.as_offered(), &state.user_id, material)
        .and_then(|key| open_sealed_item(&key, &SealedItem::from_authority(item)))
        .is_ok();
    if !opens {
        state.needs_refresh = true;
        return false;
    }
    state.put_item(item.as_ref().clone());
    is_waiting || state.item(item_id) == Some(item.as_ref())
}

/// Keeps what the Server does not have any more as changes that were not saved, and the person decides.
///
/// Every change of an Item raises its version, and what was here before the first page was at the Server
/// by then. So an honest Server that sends an older version was restored from a backup. Whether an Item that
/// is missing was deleted, `meanwhile` tells.
///
/// Answers `false` when nobody can compare, because the Account is locked.
fn keep_what_is_newer_here(
    state: &mut AccountState,
    before: &AccountState,
    (vaults, items, meanwhile): (&[AuthorityVaultRecord], &[AuthorityItemRecord], &Meanwhile),
    kept: &BTreeSet<String>,
    material: Option<&VaultKeyMaterial>,
) -> bool {
    let items: HashMap<_, _> = items.iter().map(|item| (item.id.as_str(), item)).collect();
    type Versions = (i32, i32);
    let lost = |vault_id: &str, item_id: &str, had: Versions, at: &str| match items.get(item_id) {
        Some(now) => now.is_older_than(had.0, had.1),
        None => meanwhile.has_lost(vault_id, item_id, at),
    };
    let is_another = |item_id: &str, version: i32, content: &str| {
        let now = items.get(item_id);
        now.is_some_and(|now| now.version == version && now.encrypted_data != content)
    };
    // After a restore the numbers go on from an earlier one, so a higher one does not say that somebody has seen this.
    let may_be_lost = |item_id: &str, version: i32, content: &str, author: &str| {
        let now = items.get(item_id);
        matches!(meanwhile, Meanwhile::Restored(_))
            && author == state.user_id
            && now.is_some_and(|now| now.version > version && now.encrypted_data != content)
    };
    let has_the_same_key = |vault_id: &str, key_version: Option<i32>| {
        let now = vaults.iter().find(|vault| vault.id == vault_id);
        now.map(|vault| vault.key_version) == key_version
    };
    let is_newer = |item: &&Arc<AuthorityItemRecord>| {
        // Nobody misses what is gone from the Trash. But the Server says what lies there, so an older content that comes
        // back from it is not what the person wanted. A Vault that stays as it is loses nothing.
        (item.deleted_at.is_none() || items.contains_key(item.id.as_str()))
            && state.stays(&item.vault_id)
            && !kept.contains(&item.vault_id)
            && (lost(
                &item.vault_id,
                &item.id,
                (item.version, item.encryption_version),
                &item.updated_at,
            ) || (matches!(meanwhile, Meanwhile::Restored(_))
                || has_the_same_key(
                    &item.vault_id,
                    before.vault(&item.vault_id).map(|vault| vault.key_version),
                ))
                && is_another(&item.id, item.version, &item.encrypted_data)
                || may_be_lost(
                    &item.id,
                    item.version,
                    &item.encrypted_data,
                    &item.encrypted_by_user_id,
                ))
    };
    let newer: Vec<_> = before.items.values().filter(is_newer).cloned().collect();
    // The Server says nothing about a Vault that stays at home, so nothing of it is lost.
    let applied = before.waiting();
    let applied = applied.filter(|work| work.applied && !state.is_hidden(work));
    let applied = applied.filter(|work| {
        let lost = |id: &str, had| lost(work.vault_id(), id, had, &work.accepted_at);
        match (work.target.item_id(), &work.overlay, work.imported()) {
            // The Server has taken it. Another content under its number is of another history, unless the
            // Vault has a new key.
            (Some(item_id), Some(own), _) => {
                let key_version = work.sealed_under.as_ref().map(|it| it.key_version);
                work.has_content()
                    && (lost(item_id, (own.version, own.encryption_version))
                        || has_the_same_key(work.vault_id(), key_version)
                            && is_another(item_id, own.version, &own.encrypted_data)
                        || may_be_lost(item_id, own.version, &own.encrypted_data, &state.user_id))
            }
            (_, _, Some(body)) => body.items.iter().any(|item| lost(&item.item_id, (1, 1))),
            _ => false,
        }
    });
    let mut applied: Vec<_> = applied.collect();
    // The first change of an Item takes the later ones along.
    applied.sort_by_key(|work| work.position);
    if newer.is_empty() && applied.is_empty() {
        return true;
    }
    let Some(material) = material else {
        return false;
    };
    let key_of = |vault: Option<&AuthorityVaultRecord>| {
        unwrap_vault_key(vault?, &state.user_id, material).ok()
    };
    let mut kept = Vec::new();
    let mut sealed_under = HashMap::new();
    for item in &newer {
        let Some(key) = key_of(before.vault(&item.vault_id)) else {
            // Its Vault was made with a master password that does not count any more.
            state.lost_changes = state.lost_changes.saturating_add(1);
            continue;
        };
        let says_the_same = items.get(item.id.as_str()).is_some_and(|now| {
            let there = key_of(vaults.iter().find(|vault| vault.id == now.vault_id));
            let there = there.and_then(|key| open(&key, now));
            now.encrypted_data == item.encrypted_data
                || there.is_some_and(|there| open(&key, item).as_ref() == Some(&there))
        });
        let is_changed_since = state
            .waiting_change_of(&item.id)
            .is_some_and(|change| change.has_content());
        if says_the_same || is_changed_since {
            continue;
        }
        let vault = &before.vaults[&item.vault_id];
        let sealed_under = sealed_under
            .entry(item.vault_id.clone())
            .or_insert_with(|| seal_for_this_account(vault, &state.user_id, &key, material))
            .clone();
        kept.push(newer_here(item, sealed_under));
    }
    for work in applied {
        state.refuse(&work.operation_id, RejectionCode::ServerIsOlder);
    }
    for work in kept {
        // Only a Vault that the person is deleting takes nothing more.
        let _ = state.accept(work);
    }
    true
}

fn open(key: &[u8], item: &AuthorityItemRecord) -> Option<Zeroizing<String>> {
    open_sealed_item(key, &SealedItem::from_authority(item)).ok()
}

/// An Item as this Device had it, in the form of an edit that the Server has refused.
fn newer_here(item: &AuthorityItemRecord, sealed_under: Option<SealedUnder>) -> OperationRecord {
    OperationRecord {
        operation_id: bittery_crypto_core::generate_uuid(),
        accepted_as: None,
        stands_for: Vec::new(),
        accepted_at: item.updated_at.clone(),
        position: 0,
        kind: OperationKind::UpdateItem,
        came_from: Vec::new(),
        target: ResourceRef::Item {
            item_id: item.id.clone(),
            vault_id: item.vault_id.clone(),
        },
        // It is never sent. Whatever the person decides is a change of its own.
        request: ImmutableHttpRequest {
            method: HttpMethod::Patch,
            path: String::new(),
            headers: Vec::new(),
            body: Vec::new(),
        },
        overlay: Some(ItemOverlay {
            category: item.category.clone(),
            encrypted_data: item.encrypted_data.clone(),
            encryption_iv: item.encryption_iv.clone(),
            encryption_algorithm: item.encryption_algorithm.clone(),
            encryption_version: item.encryption_version,
            encrypted_by_user_id: item.encrypted_by_user_id.clone(),
            version: item.version,
            created_at: item.created_at.clone(),
            updated_at: item.updated_at.clone(),
            deleted_at: None,
            attachments: item.attachments.clone(),
            permanently_deleted: false,
        }),
        sealed_under,
        superseded: false,
        applied: false,
        rejected: Some(RejectionCode::ServerIsOlder),
    }
}

fn place(cursor: &SyncCursorResponse) -> SyncCursor {
    SyncCursor::CapturedValue {
        id: cursor.id.clone(),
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
fn read_page(page: BootstrapItemsResponse, http: &AuthHttpClient<'_>) -> Option<Page> {
    Some(match page {
        BootstrapItemsResponse::Vaults {
            has_more,
            next_cursor,
            sync_cursor,
            vaults,
        } => {
            let vaults = vaults
                .iter()
                .map(|vault| authority_vault(vault, http))
                .collect::<Result<_, _>>();
            Page {
                phase: "vaults",
                has_more,
                next_cursor,
                watermark: place(&sync_cursor),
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
            watermark: place(&sync_cursor),
            vaults: Vec::new(),
            items: items.iter().map(authority_item_from_bootstrap).collect(),
        },
    })
}

fn authority_vault(
    vault: &BootstrapVaultSummary,
    http: &AuthHttpClient<'_>,
) -> Result<AuthorityVaultRecord, RuntimeError> {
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
        image_url: {
            let mut picture = vault.image_url.clone();
            http.stable_picture(&mut picture);
            picture
        },
        short_form: vault.short_form.clone(),
        color: vault.color,
        encrypted_vault_key: vault.encrypted_vault_key.clone(),
        key_version: vault.key_version,
        key_rotation_due: vault.key_rotation_due,
        role: vault_role(&vault.role),
        members: vault.members.iter().map(vault_member).collect(),
        former_members: vault.former_members.iter().map(former_member).collect(),
        offered_key: None,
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
        category: item.category.into(),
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
    attachment: &VaultAttachmentResponse,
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
