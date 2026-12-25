//! What somebody could see before they lost access to a Vault, and what of it still counts.
//!
//! The Server says who lost which Vault and when, and since when each Item is in its Vault. When a
//! password changed stands in the Item. So every Device finds the same passwords by itself, and only
//! what this person ticked off is remembered, on this Device.
use super::device_notes::Handled;
use super::team_admin::require_identifier;
use super::*;
use crate::{
    auth_http::TeamAdminMutationRoute,
    protocol::{EndedAccess, FormerMember, PublicItemDraft, SeenPassword},
    replica::FormerMemberRecord,
    PublicLoginItemData,
};
use foreground_server::{ForegroundServerErrors, ForegroundServerFlow};
use std::collections::{BTreeMap, HashSet};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

const ERRORS: ForegroundServerErrors = ForegroundServerErrors {
    authentication_required,
    unreachable: RuntimeErrorCode::ConnectionRequired,
};

/// A Login of the list, with what a comparison needs.
struct Login<'a> {
    item: &'a ItemProjection,
    /// The current one first, each with the time since when the Login has it. `None` is the beginning.
    passwords: Vec<(&'a str, Option<OffsetDateTime>)>,
    /// `None` while a Move waits: nobody has seen the Item in the new Vault.
    in_vault_since: Option<OffsetDateTime>,
}

impl<'a> Login<'a> {
    fn of(state: &AccountState, item: &'a ItemProjection) -> Option<Self> {
        let PublicItemDraft::Login(data) = &item.data else {
            return None;
        };
        if item.unsaved.is_some() || data.password.as_ref().is_none_or(String::is_empty) {
            return None;
        }
        let confirmed = state.item(&item.item_id);
        let confirmed = confirmed.filter(|confirmed| confirmed.vault_id == item.vault_id);
        Some(Self {
            item,
            passwords: passwords(data, moment(&item.updated_at)),
            in_vault_since: confirmed.and_then(|item| moment(&item.in_vault_since)),
        })
    }

    /// Until when somebody saw this Login, who lost access to these Vaults.
    fn was_seen(&self, vaults: &BTreeMap<&str, OffsetDateTime>) -> Option<OffsetDateTime> {
        let ended = *vaults.get(self.item.vault_id.as_str())?;
        self.in_vault_since
            .is_some_and(|since| since <= ended)
            .then_some(ended)
    }

    /// The one that it had then.
    fn password_at(&self, ended: OffsetDateTime) -> &'a str {
        let mut passwords = self.passwords.iter();
        let then = passwords.find(|(_, since)| since.is_none_or(|since| since <= ended));
        then.map_or("", |(password, _)| password)
    }
}

/// An entry of the history names the time when the next password took its place, by the clock of the Device
/// that did it. That may have been ahead, but nothing is newer than the last change that the Server has.
fn passwords(
    data: &PublicLoginItemData,
    updated_at: Option<OffsetDateTime>,
) -> Vec<(&str, Option<OffsetDateTime>)> {
    let at = |spelled| {
        let at = moment(spelled)?;
        Some(updated_at.map_or(at, |updated_at| at.min(updated_at)))
    };
    let mut before: Vec<_> = data
        .password_history
        .iter()
        .map(|entry| (at(&entry.changed_at), entry.password.as_str()))
        .collect();
    before.sort_by_key(|(until, _)| std::cmp::Reverse(*until));
    let since = before.iter().map(|(until, _)| *until).chain([None]);
    let current = data.password.as_deref().unwrap_or_default();
    let passwords = [current]
        .into_iter()
        .chain(before.iter().map(|(_, it)| *it));
    passwords.zip(since).collect()
}

pub(super) fn moment(spelled: &str) -> Option<OffsetDateTime> {
    OffsetDateTime::parse(spelled, &Rfc3339).ok()
}

/// Somebody who lost several Vaults is there once.
pub(super) fn former_members(
    state: &AccountState,
    items: &[ItemProjection],
    handled: &Handled,
) -> Vec<FormerMember> {
    let mut endings: BTreeMap<&str, Vec<(&str, &FormerMemberRecord)>> = BTreeMap::new();
    for vault in state.vaults.values() {
        for former in &vault.former_members {
            let of_the_person = endings.entry(&former.user_id).or_default();
            of_the_person.push((vault.id.as_str(), former));
        }
    }
    if endings.is_empty() {
        return Vec::new();
    }
    let logins: Vec<_> = items
        .iter()
        .filter_map(|item| Login::of(state, item))
        .collect();
    let mut people: Vec<_> = endings
        .into_iter()
        .map(|(user_id, endings)| former_member(user_id, endings, &logins, handled))
        .filter(|person| person.handled > 0 || !person.passwords.is_empty())
        .collect();
    people.sort_by(|left, right| right.vaults[0].ended_at.cmp(&left.vaults[0].ended_at));
    people
}

fn former_member(
    user_id: &str,
    mut endings: Vec<(&str, &FormerMemberRecord)>,
    logins: &[Login<'_>],
    handled: &Handled,
) -> FormerMember {
    endings.sort_by(|(_, left), (_, right)| right.access_ended_at.cmp(&left.access_ended_at));
    let (_, last) = endings[0];
    let vaults: BTreeMap<_, _> = endings
        .iter()
        .filter_map(|(vault_id, former)| Some((*vault_id, moment(&former.access_ended_at)?)))
        .collect();
    let last_ended = vaults.values().max().copied();
    let mut seen: HashMap<&str, &str> = HashMap::new();
    for login in logins {
        if let Some(ended) = login.was_seen(&vaults) {
            let password = login.password_at(ended);
            seen.entry(password).or_insert(&login.item.item_id);
        }
    }
    let (mut passwords, mut done) = (Vec::new(), 0);
    for login in logins.iter().filter(|it| it.item.deleted_at.is_none()) {
        let item_id = login.item.item_id.as_str();
        let own = login.was_seen(&vaults);
        let current = login.passwords[0].0;
        let Some(first) = seen.get(current) else {
            // It had one of these passwords until somebody changed it.
            let is_changed = login.passwords.windows(2).any(|pair| {
                let [(_, replaced_at), (before, _)] = pair else {
                    return false;
                };
                seen.contains_key(before) && *replaced_at > last_ended
            });
            done += u32::from(own.is_some() || is_changed);
            continue;
        };
        if last_ended.is_some_and(|ended| handled.covers(item_id, ended)) {
            done += 1;
            continue;
        }
        let is_own = own.is_some_and(|ended| login.password_at(ended) == current);
        passwords.push(SeenPassword {
            item_id: item_id.to_owned(),
            same_as: (!is_own).then(|| (*first).to_owned()),
        });
    }
    let vaults = endings.iter().map(|(vault_id, former)| EndedAccess {
        vault_id: (*vault_id).to_owned(),
        ended_at: former.access_ended_at.clone(),
    });
    FormerMember {
        user_id: user_id.to_owned(),
        name: last.name.clone(),
        vaults: vaults.collect(),
        passwords,
        handled: done,
    }
}

/// When the last of all these people lost access.
pub(super) fn last_ending(state: &AccountState) -> Option<OffsetDateTime> {
    let former = state.vaults.values().flat_map(|it| &it.former_members);
    former
        .filter_map(|former| moment(&former.access_ended_at))
        .max()
}

impl Runtime {
    /// Before somebody loses access. Afterwards `former_members` names the same ones.
    pub(super) fn count_passwords_seen(
        &self,
        account_id: &AccountId,
        vault_ids: &[String],
    ) -> Answer {
        self.about_the_shown(account_id, |shown, state| {
            let logins = shown.items.iter();
            let logins: Vec<_> = logins.filter_map(|item| Login::of(state, item)).collect();
            let seen: HashSet<_> = logins
                .iter()
                .filter(|login| vault_ids.contains(&login.item.vault_id))
                .map(|login| login.passwords[0].0)
                .collect();
            let here = logins.iter().filter(|it| it.item.deleted_at.is_none());
            let count = here.filter(|login| seen.contains(login.passwords[0].0));
            Ok(RuntimeResponse::PasswordsSeenCounted {
                count: u32::try_from(count.count()).unwrap_or(u32::MAX),
            })
        })
    }

    /// Nobody who manages these Vaults sees the person there any more. What is hidden already stays so
    /// when a later one fails, and asking again does the rest.
    pub(super) async fn hide_former_member(
        &self,
        account_id: AccountId,
        user_id: String,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        require_identifier(&user_id)?;
        let flow = ForegroundServerFlow::open(self, &account_id, &cancellation, ERRORS).await?;
        let is_noted = |vault: &&Arc<crate::replica::AuthorityVaultRecord>| {
            vault.former_members.iter().any(|it| it.user_id == user_id)
        };
        for vault in flow.expected.vaults.values().filter(is_noted) {
            flow.send(&TeamAdminMutationRoute::HideFormerMember {
                vault_id: &vault.id,
                user_id: &user_id,
            })
            .await?;
        }
        flow.refresh_authority().await;
        Ok(RuntimeResponse::FormerMemberHidden { user_id })
    }
}

fn authentication_required() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AuthenticationRequired,
        "hiding a former Member requires an unlocked Account and Session",
    )
}
