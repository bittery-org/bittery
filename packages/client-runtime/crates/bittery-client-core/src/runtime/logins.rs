//! Which Logins belong to the page that somebody looks at. The rules are in `websites.rs`.
use super::*;
use crate::{
    protocol::{LoginForPage, LoginsForPage, PublicItemDraft, PublicLoginItemData, SimilarLogin},
    websites::{fit, likeness, loses_encryption, page, Fit, Likeness},
    VaultProjection, VaultProjectionRole,
};
use std::cmp::Reverse;

/// A Login of an open Account that is neither in the Trash nor a change that was not saved.
pub(super) struct OpenLogin<'a> {
    pub(super) account_id: &'a AccountId,
    pub(super) item: &'a ItemProjection,
    pub(super) data: &'a PublicLoginItemData,
    pub(super) vault: &'a VaultProjection,
    /// When it was used last on this Device.
    pub(super) used: Option<u64>,
}

impl OpenLogin<'_> {
    pub(super) fn addresses(&self) -> impl Iterator<Item = &String> {
        self.data.url.iter().chain(&self.data.urls)
    }
}

pub(super) fn is_here(item: &ItemProjection) -> bool {
    item.deleted_at.is_none() && item.unsaved.is_none()
}

struct Found {
    login: LoginForPage,
    used: Option<u64>,
}

impl Runtime {
    /// Goes through the Logins of every open Account. What a host gets of it counts until one of them
    /// locks, so the caller hands the lifetimes over with its answer.
    pub(super) fn each_login(
        &self,
        mut look: impl FnMut(OpenLogin<'_>),
    ) -> Result<Vec<Alive>, RuntimeError> {
        self.ensure_open()?;
        let mut accounts = self.unlocked_accounts();
        accounts.sort_by(|one, other| one.as_str().cmp(other.as_str()));
        let sessions = accounts.iter().filter_map(|account_id| {
            let session = self.opened(account_id)?;
            Some((account_id, session))
        });
        let mut belongs_to = Vec::new();
        for (account_id, session) in sessions {
            let shown = session.shown();
            for item in shown.items.iter().filter(|item| is_here(item)) {
                let PublicItemDraft::Login(data) = &item.data else {
                    continue;
                };
                let mut vaults = shown.vaults.list.iter();
                let Some(vault) = vaults.find(|vault| vault.vault_id == item.vault_id) else {
                    continue;
                };
                look(OpenLogin {
                    account_id,
                    item,
                    data,
                    vault,
                    used: shown.used.of_item(&item.item_id),
                });
            }
            belongs_to.push(session.alive.clone());
        }
        Ok(belongs_to)
    }

    pub(super) fn find_logins(&self, address: &str) -> Answer {
        let mut fitting = Vec::new();
        let mut similar = Vec::new();
        // A page that is no website simply has no login.
        let page = page(address);
        let looked = self.each_login(|login| {
            let Some(page) = &page else { return };
            let others = login.vault.members.iter().filter(|it| !it.is_you).count();
            let found = |address: &String, is_exact| Found {
                login: LoginForPage {
                    account_id: login.account_id.clone(),
                    item_id: login.item.item_id.clone(),
                    title: login.data.title.clone(),
                    user_name: login.data.username.clone().unwrap_or_default(),
                    vault_id: login.vault.vault_id.clone(),
                    vault_name: login.vault.name.clone(),
                    address: address.clone(),
                    is_exact,
                    loses_encryption: loses_encryption(address, page),
                    can_add_address: login.vault.role != VaultProjectionRole::ReadOnly,
                    other_people: u32::try_from(others).unwrap_or(u32::MAX),
                },
                used: login.used,
            };
            let fits = login
                .addresses()
                .filter_map(|it| Some((fit(it, page)?, it)));
            // Somebody may have saved the page with and without encryption.
            let best = fits.min_by_key(|(fit, it)| (*fit, loses_encryption(it, page)));
            if let Some((fit, address)) = best {
                fitting.push(found(address, fit == Fit::Exact));
                return;
            }
            let alike = login
                .addresses()
                .filter_map(|it| Some((likeness(it, page)?, it)));
            if let Some((likeness, address)) = alike.min_by_key(|(likeness, _)| *likeness) {
                similar.push((likeness, found(address, false)));
            }
        });
        let belongs_to = match looked {
            Ok(belongs_to) => belongs_to,
            Err(error) => return Answer::from(Err(error)),
        };
        if fitting.iter().any(|found| found.login.is_exact) {
            fitting.retain(|found| found.login.is_exact);
        }
        let order = |found: &Found| {
            let name = |name: &str| name.to_lowercase();
            let login = &found.login;
            (
                Reverse(found.used),
                name(&login.vault_name),
                name(&login.title),
                name(&login.user_name),
            )
        };
        fitting.sort_by_cached_key(order);
        similar.sort_by_cached_key(|(likeness, found)| (*likeness, order(found)));
        let similar = similar.into_iter().next().filter(|_| fitting.is_empty());
        let logins = LoginsForPage {
            logins: fitting.into_iter().map(|found| found.login).collect(),
            similar: similar.map(|(likeness, found)| SimilarLogin {
                login: found.login,
                is_suspicious: likeness == Likeness::Similar,
            }),
        };
        Answer {
            outcome: Ok(RuntimeResponse::LoginsFound { logins }),
            belongs_to,
        }
    }
}
