//! What a host sees of the Accounts. Everything here runs under the mutex of `session.rs`.
use super::item_list::{item_list, item_places, open_item, Visit, Wanted};
use super::password_report::password_report;
use super::session::Access;
use super::shown_items::{ShownItems, ShownVaults};
use super::*;
use crate::{
    replica::{
        AuthorityVaultRecord, AuthorityVaultRole, AuthorityVaultType, OperationRecord, VaultMember,
    },
    AccountStatus, FormerMember, ItemsProjection, ItemsUpdate, LastUsed, LeakCheck,
    RuntimeStatusProjection, VaultMemberProjection, VaultProjection, VaultProjectionRole,
    VaultProjectionType, WritableVaultCatalogProjection, WritableVaultProjection,
};

type VaultsOf = (AccountId, Arc<ShownVaults>);

/// The number of the Items, and what is made from them.
type SeenItems = (u64, Arc<LastUsed>, Arc<Vec<FormerMember>>, Arc<LeakCheck>);

/// What a report was made from: the Items, who left, the leaks, and the ratings.
type SeenReport = (u64, Arc<Vec<FormerMember>>, Arc<LeakCheck>, u64);

/// What an observer got last. The same is not sent to it again.
#[derive(Default)]
pub(super) struct SeenParts {
    vaults: Vec<VaultsOf>,
    items: Option<SeenItems>,
    /// Of a list: which Items it was made of, and where its rows were as somebody came to it.
    list: Option<u64>,
    visit: Visit,
    report: Option<SeenReport>,
}

impl SeenParts {
    pub(super) fn has(&self, vaults: &[VaultsOf]) -> bool {
        let is_same = |(one, other): (&VaultsOf, &VaultsOf)| {
            one.0 == other.0 && Arc::ptr_eq(&one.1, &other.1)
        };
        self.vaults.len() == vaults.len() && self.vaults.iter().zip(vaults).all(is_same)
    }

    /// Answers whether they are other ones than before.
    fn take_over(&mut self, vaults: Vec<VaultsOf>) -> bool {
        let is_new = !self.has(&vaults);
        self.vaults = vaults;
        is_new
    }
}

/// Something changed that this observation does not show.
pub(super) fn is_empty_update(projection: &RuntimeProjection) -> bool {
    let RuntimeProjection::ItemsUpdate(update) = projection else {
        return false;
    };
    update.items.is_none()
        && update.vaults.is_none()
        && update.last_used.is_none()
        && update.former_members.is_none()
        && update.leak_check.is_none()
}

impl Runtime {
    pub(super) fn projection(
        &self,
        access: &Access,
        request: &ObservationRequest,
        seen: &mut SeenParts,
    ) -> Result<RuntimeProjection, RuntimeError> {
        let mut projection = self.projection_as_stored(access, request, seen)?;
        open_pictures(access, request.account_id(), &mut projection);
        Ok(projection)
    }

    fn projection_as_stored(
        &self,
        access: &Access,
        request: &ObservationRequest,
        seen: &mut SeenParts,
    ) -> Result<RuntimeProjection, RuntimeError> {
        Ok(match request {
            ObservationRequest::TravelMode { account_id } => {
                RuntimeProjection::TravelMode(crate::TravelModeProjection {
                    account_id: account_id.clone(),
                    revision: access.revision,
                    is_on: self.require_snapshot(account_id)?.is_travelling(),
                })
            }
            ObservationRequest::WritableVaultCatalog => {
                let open = self.open_vaults(access);
                seen.take_over(open.clone());
                RuntimeProjection::WritableVaultCatalog(WritableVaultCatalogProjection {
                    revision: access.revision,
                    vaults: writable_vaults(&open),
                })
            }
            ObservationRequest::Operations { account_id } => {
                let state = self.require_snapshot(account_id)?;
                RuntimeProjection::Operations(crate::OperationsProjection {
                    account_id: account_id.clone(),
                    replica_revision: state.revision,
                    operations: all_operations(&state),
                })
            }
            ObservationRequest::Items { account_id } => self.items(access, account_id, seen)?,
            ObservationRequest::ItemList {
                account_id,
                place,
                sorting,
                utc_offset_minutes,
            } => {
                let state = self.require_snapshot(account_id)?;
                let session = access.session(account_id).ok_or_else(locked)?;
                let shown = session.shown();
                let vaults = vaults_that_are_here(&shown, &state);
                seen.take_over(vec![(account_id.clone(), vaults.clone())]);
                seen.list = Some(shown.items_number);
                let wanted = Wanted {
                    place,
                    sorting: *sorting,
                    utc_offset_minutes: *utc_offset_minutes,
                    now_ms: self.now(),
                };
                let visit = &mut seen.visit;
                let list = item_list(account_id, &shown, &vaults.list, &wanted, visit);
                RuntimeProjection::ItemList(list)
            }
            ObservationRequest::ItemPlaces { account_id } => {
                let state = self.require_snapshot(account_id)?;
                let session = access.session(account_id).ok_or_else(locked)?;
                let shown = session.shown();
                let vaults = vaults_that_are_here(&shown, &state);
                RuntimeProjection::ItemPlaces(item_places(account_id, &shown, &vaults, &state))
            }
            ObservationRequest::PasswordReport { account_id } => {
                let state = self.require_snapshot(account_id)?;
                let session = access.session(account_id).ok_or_else(locked)?;
                let shown = session.shown();
                let vaults = vaults_that_are_here(&shown, &state);
                // They compare Items of several Vaults, so while one is going there are none.
                let is_behind = !Arc::ptr_eq(&vaults, &shown.vaults);
                let former_members = shown.former_members.as_slice();
                let former_members = if is_behind { &[] } else { former_members };
                seen.take_over(vec![(account_id.clone(), vaults.clone())]);
                let ratings = session.ratings();
                seen.report = Some(seen_report(&shown, ratings.number));
                let report = password_report(account_id, &shown, &vaults, former_members, &ratings);
                RuntimeProjection::PasswordReport(report)
            }
            ObservationRequest::OpenItem {
                account_id,
                item_id,
            } => {
                let state = self.require_snapshot(account_id)?;
                let session = access.session(account_id).ok_or_else(locked)?;
                let item = open_item(account_id, &session.shown(), &state, item_id);
                RuntimeProjection::OpenItem(Box::new(item))
            }
            ObservationRequest::RuntimeStatus { account_id } => {
                let accounts = self.statuses(access, account_id.as_ref());
                if account_id.is_some() && accounts.is_empty() {
                    // The caller asks for one Account, and there is no empty answer about it.
                    self.require_snapshot(account_id.as_ref().expect("it is there"))?;
                }
                RuntimeProjection::RuntimeStatus(RuntimeStatusProjection {
                    account_id: account_id.clone(),
                    revision: access.revision,
                    accounts,
                    closed: self.is_closed(),
                })
            }
        })
    }

    fn items(
        &self,
        access: &Access,
        account_id: &AccountId,
        seen: &mut SeenParts,
    ) -> Result<RuntimeProjection, RuntimeError> {
        let state = self.require_snapshot(account_id)?;
        let session = access.session(account_id).ok_or_else(locked)?;
        let shown = session.shown();
        let shown_state = shown.state.as_ref().unwrap_or(&state);
        let (account_id, replica_revision) = (account_id.clone(), shown_state.revision);
        // The plaintext may be one change behind. Then nothing of a Vault that is gone meanwhile is in
        // the frame, and the next one is complete again.
        let is_here = |vault_id: &String| state.vaults.contains_key(vault_id);
        let vaults = vaults_that_are_here(&shown, &state);
        let is_behind = !Arc::ptr_eq(&vaults, &shown.vaults);
        let is_known = seen.items.is_some() && !is_behind;
        let has_new_vaults = seen.take_over(vec![(account_id.clone(), vaults.clone())]);
        let before = seen.items.replace((
            shown.items_number,
            shown.last_used.clone(),
            shown.former_members.clone(),
            shown.leak_check.clone(),
        ));
        if is_known {
            let before = before.expect("it was seen");
            let has_new_items = before.0 != shown.items_number;
            let has_new_times = !Arc::ptr_eq(&before.1, &shown.last_used);
            let has_new_leaks = !Arc::ptr_eq(&before.3, &shown.leak_check);
            let has_new_lists = !Arc::ptr_eq(&before.2, &shown.former_members);
            return Ok(RuntimeProjection::ItemsUpdate(ItemsUpdate {
                account_id,
                replica_revision,
                items: has_new_items.then(|| shown.items.clone()),
                unreadable: has_new_items.then(|| shown.unreadable.clone()),
                unsaved: has_new_items.then(|| shown.unsaved.clone()),
                next_vault_color: has_new_vaults.then(|| vaults.next_color(&state)),
                vaults: has_new_vaults.then(|| vaults.list.clone()),
                last_used: has_new_times.then(|| LastUsed::clone(&shown.last_used)),
                former_members: has_new_lists.then(|| shown.former_members.to_vec()),
                leak_check: has_new_leaks.then(|| LeakCheck::clone(&shown.leak_check)),
            }));
        }
        if is_behind {
            *seen = SeenParts::default();
        }
        let items = shown.items.iter().filter(|item| is_here(&item.vault_id));
        let items: Vec<_> = items.cloned().collect();
        let is_shown = |item_id: &String| items.iter().any(|item| item.item_id == *item_id);
        let mut leak_check = LeakCheck::clone(&shown.leak_check);
        if is_behind {
            leak_check.leaked.retain(is_shown);
            leak_check.unchecked.retain(is_shown);
        }
        let unreadable = shown.unreadable.iter();
        let unreadable = unreadable.filter(|item| is_here(&item.vault_id));
        let mut last_used = LastUsed::clone(&shown.last_used);
        last_used.vaults.retain(|vault_id, _| is_here(vault_id));
        last_used
            .items
            .retain(|item_id, _| items.iter().any(|item| item.item_id == *item_id));
        Ok(RuntimeProjection::Items(ItemsProjection {
            account_id,
            replica_revision,
            unreadable: unreadable.cloned().collect(),
            unsaved: shown.unsaved.clone(),
            next_vault_color: vaults.next_color(&state),
            vaults: vaults.list.clone(),
            last_used,
            // They compare Items of several Vaults, so while one is going there are none.
            former_members: if is_behind {
                Vec::new()
            } else {
                shown.former_members.to_vec()
            },
            leak_check,
            items,
        }))
    }

    /// Whether this observer got the same list already. A use changes no row, and rows keep their place.
    pub(super) fn has_same_list(
        &self,
        access: &Access,
        request: &ObservationRequest,
        seen: &SeenParts,
    ) -> bool {
        let ObservationRequest::ItemList { account_id, .. } = request else {
            return false;
        };
        let state = self.replica.snapshot(account_id);
        let (Some(state), Some(session)) = (state, access.session(account_id)) else {
            return false;
        };
        let shown = session.shown();
        let vaults = vaults_that_are_here(&shown, &state);
        seen.list == Some(shown.items_number) && seen.has(&[(account_id.clone(), vaults)])
    }

    /// Whether this observer got the same report already.
    pub(super) fn has_same_report(
        &self,
        access: &Access,
        request: &ObservationRequest,
        seen: &SeenParts,
    ) -> bool {
        let ObservationRequest::PasswordReport { account_id } = request else {
            return false;
        };
        let state = self.replica.snapshot(account_id);
        let (Some(state), Some(session)) = (state, access.session(account_id)) else {
            return false;
        };
        let shown = session.shown();
        let vaults = vaults_that_are_here(&shown, &state);
        let now = seen_report(&shown, session.ratings().number);
        let is_same = seen.report.as_ref().is_some_and(|before| {
            (before.0, before.3) == (now.0, now.3)
                && Arc::ptr_eq(&before.1, &now.1)
                && Arc::ptr_eq(&before.2, &now.2)
        });
        is_same && seen.has(&[(account_id.clone(), vaults)])
    }

    /// The Vaults of every Account that is open.
    pub(super) fn open_vaults(&self, access: &Access) -> Vec<VaultsOf> {
        let open = |state: Arc<AccountState>| {
            let session = access.session(&state.account_id)?;
            let vaults = vaults_that_are_here(&session.shown(), &state);
            Some((state.account_id.clone(), vaults))
        };
        self.replica
            .snapshots()
            .into_iter()
            .filter_map(open)
            .collect()
    }

    fn statuses(&self, access: &Access, only: Option<&AccountId>) -> Vec<AccountStatus> {
        let states = self.replica.snapshots().into_iter();
        let states = states.filter(|state| only.is_none_or(|only| *only == state.account_id));
        let status = |state: Arc<AccountState>| {
            let account = access.accounts.get(&state.account_id);
            AccountStatus {
                account_id: state.account_id.clone(),
                replica_revision: state.revision,
                access: account.map_or(AccountAccessState::SignedOut, |account| account.state()),
                display_identity: account.and_then(|account| account.identity.clone()),
                waiting_reason: account.and_then(|account| account.waiting_reason),
                lost_changes: state.lost_changes,
                unsaved_changes: u32::try_from(state.unsaved().count()).unwrap_or(u32::MAX),
                unsent_changes: u32::try_from(state.waiting().filter(|work| !work.applied).count())
                    .unwrap_or(u32::MAX),
                offline: account.and_then(|account| account.contact.offline(&state)),
            }
        };
        states.map(status).collect()
    }
}

fn seen_report(shown: &ShownItems, ratings: u64) -> SeenReport {
    let (former_members, leaks) = (shown.former_members.clone(), shown.leak_check.clone());
    (shown.items_number, former_members, leaks, ratings)
}

/// The pictures of Vaults, as an `<img>` can load them. The Server's own address of a picture is stored
/// without the key, so that a new secret leaves nothing old behind.
fn open_pictures(
    access: &Access,
    account_id: Option<&AccountId>,
    projection: &mut RuntimeProjection,
) {
    let open = |account_id: &AccountId, picture: &mut Option<String>| {
        let account = access.accounts.get(account_id);
        if let Some(identity) = account.and_then(|account| account.identity.as_ref()) {
            open_picture(
                picture,
                &identity.server_url,
                identity.picture_key.as_deref(),
            );
        }
    };
    if let RuntimeProjection::WritableVaultCatalog(catalog) = projection {
        for vault in &mut catalog.vaults {
            open(&vault.account_id, &mut vault.image_url);
        }
        return;
    }
    let vaults = match projection {
        RuntimeProjection::Items(items) => Some(&mut items.vaults),
        RuntimeProjection::ItemsUpdate(update) => update.vaults.as_mut(),
        RuntimeProjection::ItemPlaces(places) => Some(&mut places.vaults),
        _ => None,
    };
    for (vault, account_id) in vaults
        .into_iter()
        .flatten()
        .zip(std::iter::repeat(account_id))
    {
        if let Some(account_id) = account_id {
            open(account_id, &mut vault.image_url);
        }
    }
}

fn locked() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "the selected Account is signed out or locked",
    )
}

/// What is shown may be one change behind, and nothing of a Vault that is gone meanwhile may be.
fn vaults_that_are_here(shown: &ShownItems, state: &AccountState) -> Arc<ShownVaults> {
    let is_here = |vault: &&VaultProjection| state.vaults.contains_key(&vault.vault_id);
    let vaults = &shown.vaults;
    if vaults.list.iter().all(|vault| is_here(&vault)) {
        return Arc::clone(vaults);
    }
    Arc::new(ShownVaults {
        list: vaults.list.iter().filter(is_here).cloned().collect(),
        next_color: vaults.next_color.clone(),
    })
}

pub(super) fn writable_vaults(open: &[VaultsOf]) -> Vec<WritableVaultProjection> {
    let of_an_account = |(account_id, vaults): &VaultsOf| {
        let writable = vaults
            .list
            .iter()
            .filter(|vault| vault.role != VaultProjectionRole::ReadOnly);
        let writable = writable.map(|vault| WritableVaultProjection {
            account_id: account_id.clone(),
            vault_id: vault.vault_id.clone(),
            name: vault.name.clone(),
            short_form: vault.short_form.clone(),
            color: vault.color.clone(),
            vault_type: vault.vault_type,
            icon: vault.icon.clone(),
            image_url: vault.image_url.clone(),
            role: vault.role,
            members: vault.members.clone(),
        });
        writable.collect::<Vec<_>>()
    };
    open.iter().flat_map(of_an_account).collect()
}

fn all_operations(state: &AccountState) -> Vec<crate::OperationProjection> {
    let known = state.operations.values();
    let mut operations: Vec<_> = known
        .flat_map(|operation| shown_operations(operation))
        .collect();
    // The Server has these, so their rows are gone. A host may still wait for one.
    operations.extend(
        state
            .applied
            .iter()
            .map(|applied| crate::OperationProjection {
                operation_id: applied.given_id.clone(),
                kind: applied.kind.into(),
                resolution: crate::OperationResolution::Applied,
                imported_count: applied.imported_count,
                rejection_code: None,
            }),
    );
    operations.sort_by(|left, right| left.operation_id.cmp(&right.operation_id));
    operations
}

/// In the spelling of the Server, which hosts turn into words.
pub(super) fn spelled(code: crate::replica::RejectionCode) -> String {
    let code = serde_json::to_value(code).ok();
    let code = code.as_ref().and_then(|code| code.as_str());
    code.unwrap_or_default().to_owned()
}

/// One answer for every identity that a host was given.
fn shown_operations(operation: &OperationRecord) -> Vec<crate::OperationProjection> {
    let shown = shown_operation(operation);
    let others = operation.stands_for.iter().map(|given_id| {
        let operation_id = given_id.clone();
        crate::OperationProjection {
            operation_id,
            ..shown.clone()
        }
    });
    others.chain([shown.clone()]).collect()
}

pub(super) fn shown_operation(operation: &OperationRecord) -> crate::OperationProjection {
    crate::OperationProjection {
        operation_id: operation.given_id().to_owned(),
        kind: operation.kind.into(),
        resolution: match operation.rejected {
            None => crate::OperationResolution::Pending,
            Some(_) => crate::OperationResolution::Rejected,
        },
        imported_count: None,
        rejection_code: operation.rejected.map(spelled),
    }
}

/// The Vaults of an Account, in the order a host can rely on. Their names were never ciphertext.
pub(super) fn visible_vaults(state: &AccountState) -> Vec<VaultProjection> {
    let vaults = state.vaults.values();
    vaults
        .map(|vault| VaultProjection {
            vault_id: vault.id.clone(),
            name: vault.name.clone(),
            short_form: vault.short_form.clone(),
            color: vault.shown_color(),
            vault_type: match vault.vault_type {
                AuthorityVaultType::Personal => VaultProjectionType::Personal,
                AuthorityVaultType::Team => VaultProjectionType::Team,
            },
            icon: vault.icon.clone(),
            image_url: vault.image_url.clone(),
            key_rotation_due: vault.key_rotation_due,
            unconfirmed_key_id: (!state.is_key_confirmed(vault)).then(|| vault.key_id()),
            role: shown_role(&vault.role),
            members: members(vault, &state.user_id),
        })
        .collect()
}

fn members(vault: &AuthorityVaultRecord, user_id: &str) -> Vec<VaultMemberProjection> {
    let member = |member: &VaultMember| VaultMemberProjection {
        user_id: member.user_id.clone(),
        name: member.name.clone(),
        email: member.email.clone(),
        role: shown_role(&member.role),
        is_you: member.user_id == user_id,
    };
    vault.members.iter().map(member).collect()
}

fn shown_role(role: &AuthorityVaultRole) -> VaultProjectionRole {
    match role {
        AuthorityVaultRole::Owner => VaultProjectionRole::Owner,
        AuthorityVaultRole::Admin => VaultProjectionRole::Admin,
        AuthorityVaultRole::Member => VaultProjectionRole::Member,
        AuthorityVaultRole::ReadOnly => VaultProjectionRole::ReadOnly,
    }
}
