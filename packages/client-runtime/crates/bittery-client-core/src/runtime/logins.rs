//! Which Logins belong to the page that somebody looks at. The rules are in `websites.rs`.
use super::item_list::vaults_in_order;
use super::item_totp::code_of;
use super::*;
use crate::{
    protocol::{
        FilledValue, LoginForPage, LoginsForPage, PageValue, PublicItemDraft, PublicLoginItemData,
        SimilarLogin, TypedLogin, WhatToSave,
    },
    server_contract::VaultRole,
    websites::{
        self, fit, has_encryption, has_same_host, is_named, likeness, loses_encryption, page, Fit,
        Likeness,
    },
    ClientPlatform, VaultProjection,
};
use std::cmp::Reverse;
use url::Url;

/// A Login of an open Account that is neither in the Trash nor a change that was not saved.
pub(super) struct OpenLogin<'a> {
    pub(super) account_id: &'a AccountId,
    pub(super) scope: &'a changes::AccountScope,
    pub(super) item: &'a ItemProjection,
    pub(super) data: &'a PublicLoginItemData,
    pub(super) vault: &'a VaultProjection,
    /// Whether it may go into a page or an app. Otherwise nobody has confirmed the key of its Vault.
    pub(super) may_be_offered: bool,
    /// Whether something new may be proposed for its Vault.
    may_be_suggested: bool,
    /// When it was used last on this Device.
    pub(super) used: Option<u64>,
    #[cfg(feature = "mobile")]
    pub(super) apps: Option<&'a super::device_notes::Apps>,
}

impl OpenLogin<'_> {
    pub(super) fn addresses(&self) -> impl Iterator<Item = &String> {
        self.data.url.iter().chain(&self.data.urls)
    }

    /// Somebody may have saved the page with and without encryption.
    fn best_address(&self, page: &Url) -> Option<(Fit, &String)> {
        let fits = self.addresses().filter_map(|it| Some((fit(it, page)?, it)));
        fits.min_by_key(|(fit, it)| (*fit, loses_encryption(it, page)))
    }

    pub(super) fn for_page(&self, page: &Url, address: &str, is_exact: bool) -> LoginForPage {
        self.shown_as(address, is_exact, loses_encryption(address, page))
    }

    pub(super) fn shown_as(
        &self,
        address: &str,
        is_exact: bool,
        loses_encryption: bool,
    ) -> LoginForPage {
        let others = self.vault.members.iter().filter(|it| !it.is_you).count();
        LoginForPage {
            account_id: self.account_id.clone(),
            item_id: self.item.item_id.clone(),
            title: self.data.title.clone(),
            user_name: self.data.username.clone().unwrap_or_default(),
            vault_id: self.vault.vault_id.clone(),
            vault_name: self.vault.name.clone(),
            address: address.to_owned(),
            is_exact,
            loses_encryption,
            can_add_address: self.vault.role != VaultRole::ReadOnly,
            other_people: u32::try_from(others).unwrap_or(u32::MAX),
        }
    }
}

pub(super) fn is_here(item: &ItemProjection) -> bool {
    item.deleted_at.is_none() && item.unsaved.is_none()
}

impl shown_items::ShownItems {
    /// The Item that somebody chose for a page or an app.
    pub(super) fn chosen(&self, item_id: &str) -> Result<Option<&ItemProjection>, RuntimeError> {
        let mut items = self.items.iter().filter(|item| is_here(item));
        let item = items.find(|item| item.item_id == item_id);
        if item.is_some_and(|item| !self.vaults.is_confirmed(&item.vault_id)) {
            return Err(super::vault_key::unconfirmed());
        }
        Ok(item)
    }
}

fn may_write(vault: &VaultProjection) -> bool {
    vault.role != VaultRole::ReadOnly && vault.unconfirmed_key_id.is_none()
}

/// A name in the address wins only if it identifies one writable Vault. Otherwise
/// prefer the most recently used private Vault of the preferred Account.
///
/// Names and Members come from the Server, so a Vault counts only if its key rests on more than that.
#[derive(Default)]
pub(super) struct VaultSuggestions {
    named: Vec<(AccountId, String)>,
    own: Option<(AccountId, String)>,
}

impl VaultSuggestions {
    pub(super) fn include(
        &mut self,
        account: &AccountId,
        shown: &shown_items::ShownItems,
        page: Option<&Url>,
    ) {
        let place = |vault: &VaultProjection| (account.clone(), vault.vault_id.clone());
        let vaults = &shown.vaults;
        let writable = || {
            let vaults_in_order = vaults_in_order(&vaults.list).filter(|vault| may_write(vault));
            vaults_in_order.filter(|vault| vaults.may_be_suggested(&vault.vault_id))
        };
        self.named.extend(
            writable()
                .filter(|vault| page.is_some_and(|page| is_named(page, &vault.name)))
                .map(place),
        );
        let mine = writable().filter(|vault| vault.members.iter().all(|member| member.is_you));
        let last = mine.min_by_key(|vault| Reverse(shown.last_used.vaults.get(&vault.vault_id)));
        self.own = self.own.take().or(last.map(place));
    }

    pub(super) fn preferred(self) -> Option<(AccountId, String)> {
        match self.named.as_slice() {
            [only] => Some(only.clone()),
            _ => self.own,
        }
    }
}

pub(super) struct Found {
    pub(super) login: LoginForPage,
    pub(super) used: Option<u64>,
}

/// The one that was used last comes first.
fn order(found: &Found) -> (Reverse<Option<u64>>, String, String, String) {
    let name = |name: &str| name.to_lowercase();
    let login = &found.login;
    (
        Reverse(found.used),
        name(&login.vault_name),
        name(&login.title),
        name(&login.user_name),
    )
}

pub(super) fn in_order(mut found: Vec<Found>) -> Vec<LoginForPage> {
    found.sort_by_cached_key(order);
    found.into_iter().map(|found| found.login).collect()
}

pub(super) fn not_here() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AccessDenied,
        "this Item does not go into the page",
    )
}

fn what_to_save(answer: WhatToSave) -> RuntimeResponse {
    RuntimeResponse::WhatToSave { answer }
}

/// What an Item has for a field, except for the one-time code.
fn value_of(item: &PublicItemDraft, value: PageValue) -> Option<String> {
    match item {
        PublicItemDraft::Login(login) => match value {
            PageValue::UserName => login.username.clone(),
            PageValue::Password => login.password.clone(),
            _ => None,
        },
        PublicItemDraft::CreditCard(card) => match value {
            PageValue::CardNumber => card.card_number.clone(),
            PageValue::CardName => card.cardholder_name.clone(),
            PageValue::CardExpiry => card.expiry_date.clone(),
            PageValue::CardCvv => card.cvv.clone(),
            _ => None,
        },
        PublicItemDraft::Identity(person) => {
            let address = person.addresses.first();
            match value {
                PageValue::Name => {
                    let names = [&person.first_name, &person.last_name];
                    let names = names.into_iter().flatten().filter(|name| !name.is_empty());
                    Some(names.cloned().collect::<Vec<_>>().join(" "))
                }
                PageValue::FirstName => person.first_name.clone(),
                PageValue::LastName => person.last_name.clone(),
                PageValue::Email => person.email.clone(),
                PageValue::Phone => Some(person.phone_numbers.first()?.number.clone()),
                PageValue::Street => Some(address?.street.clone()),
                PageValue::City => Some(address?.city.clone()),
                PageValue::State => Some(address?.state.clone()),
                PageValue::PostalCode => Some(address?.zip.clone()),
                PageValue::Country => Some(address?.country.clone()),
                PageValue::DateOfBirth => person.date_of_birth.clone(),
                _ => None,
            }
        }
        PublicItemDraft::SecureNote(_) | PublicItemDraft::Authenticator(_) => None,
    }
}

/// What the Item has of what a page wants.
pub(super) fn values_of(
    shown: &super::shown_items::ShownItems,
    session: &Session,
    item: &ItemProjection,
    wanted: &[PageValue],
    now_ms: u64,
) -> Vec<FilledValue> {
    let filled = wanted.iter().filter_map(|value| {
        let text = match value {
            // With a damaged key the rest is filled in all the same.
            PageValue::OneTimeCode if item.has_totp => {
                code_of(shown.state.as_ref()?, session, item, now_ms).ok()?
            }
            _ => value_of(&item.data, *value)?,
        };
        (!text.is_empty()).then_some(FilledValue {
            value: *value,
            text,
        })
    });
    filled.collect()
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
                    scope: &session.scope,
                    account_id,
                    item,
                    data,
                    vault,
                    may_be_offered: shown.vaults.is_confirmed(&vault.vault_id),
                    may_be_suggested: shown.vaults.may_be_suggested(&vault.vault_id),
                    used: shown.notes.of_item(&item.item_id),
                    #[cfg(feature = "mobile")]
                    apps: shown.notes.apps_of(&item.item_id),
                });
            }
            belongs_to.push(session.alive.clone());
        }
        Ok(belongs_to)
    }

    /// A browser names every port. The system of a phone does not.
    pub(super) fn leaves_port_open(&self, address: &str) -> bool {
        let config = self.auth_client_config.as_ref();
        config.is_some_and(|config| matches!(config.platform, ClientPlatform::Mobile))
            && websites::leaves_port_open(address)
    }

    /// The host has the choice of a person. Whether the Item may go into the page is decided here.
    pub(super) async fn fill_in(
        &self,
        session: &Session,
        request: RuntimeRequest,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let RuntimeRequest::FillIn {
            account_id,
            item_id,
            address,
            wanted,
            is_foreign,
            place,
        } = request
        else {
            unreachable!("only this request fills in")
        };
        let page = page(&address).ok_or_else(not_here)?;
        let is_port_open = self.leaves_port_open(&address);
        let (values, has_more) = {
            let shown = session.shown();
            let item = shown.chosen(&item_id)?.ok_or_else(not_here)?;
            let is_allowed = match &item.data {
                PublicItemDraft::Login(login) => {
                    let mut addresses = login.url.iter().chain(&login.urls);
                    let mut fits = || addresses.any(|address| fit(address, &page).is_some());
                    is_foreign || (!is_port_open && fits())
                }
                // They belong to no website. Whoever listens on the way must not get them.
                PublicItemDraft::CreditCard(_) | PublicItemDraft::Identity(_) => {
                    has_encryption(&page)
                }
                // It names no website, so only a person can say where its code goes.
                PublicItemDraft::Authenticator(_) => is_foreign,
                PublicItemDraft::SecureNote(_) => false,
            };
            if !is_allowed {
                return Err(not_here());
            }
            let now = self.moment()?;
            let values = values_of(&shown, session, item, &wanted, now.clock_ms);
            let has_more = place.is_some_and(|place| {
                let given = values.iter().map(|filled| filled.value).collect();
                let steps = &session.steps;
                steps.begin(place, item, page, is_foreign, given, now)
            });
            (values, has_more)
        };
        let _ = self.note_item_used(account_id, &item_id).await;
        Ok(RuntimeResponse::FilledIn { values, has_more })
    }

    pub(super) fn find_what_to_save(
        &self,
        typed: &TypedLogin,
        now: &str,
        preferred: Option<&AccountId>,
    ) -> Answer {
        let nothing = || Answer::from(Ok(what_to_save(WhatToSave::Nothing)));
        let (Some(page), Some(now)) = (page(&typed.address), page(now)) else {
            return nothing();
        };
        if typed.password.is_empty() {
            return nothing();
        }
        // The website that is open now did not get this password.
        if fit(&typed.address, &now).is_none() {
            return Answer::from(Ok(what_to_save(WhatToSave::Elsewhere)));
        }
        if self.unlocked_accounts().is_empty() {
            return Answer::from(Ok(what_to_save(WhatToSave::Locked)));
        }
        if self.is_quiet(&page) {
            return nothing();
        }
        let (user_name, password) = (&typed.user_name, &typed.password);
        let is_port_open = self.leaves_port_open(&typed.address);
        self.what_is_new(user_name, password, Some(&page), preferred, |login| {
            if is_port_open {
                // It may be the password of another service, so none of them is changed.
                let mut addresses = login.addresses();
                let address = addresses.find(|address| has_same_host(address, &page))?;
                let is_known = login.data.password.as_deref() == Some(&**password);
                return is_known.then(|| login.for_page(&page, address, false));
            }
            let (fit, address) = login.best_address(&page)?;
            Some(login.for_page(&page, address, fit == Fit::Exact))
        })
    }

    /// `belongs` says which Logins are for the page or the app that somebody typed this into.
    pub(super) fn what_is_new(
        &self,
        user_name: &str,
        password: &str,
        page: Option<&Url>,
        preferred: Option<&AccountId>,
        belongs: impl Fn(&OpenLogin<'_>) -> Option<LoginForPage>,
    ) -> Answer {
        let user_name = user_name.trim().to_lowercase();
        let mut is_known = false;
        let mut changed = Vec::new();
        let mut homes = Vec::new();
        let looked = self.each_login(|login| {
            let Some(shown) = belongs(&login) else {
                return;
            };
            let saved_name = login.data.username.as_deref().unwrap_or_default();
            // A page that only asks for the password does not say whose it is.
            let is_same = user_name.is_empty() || saved_name.trim().to_lowercase() == user_name;
            is_known |= is_same && login.data.password.as_deref() == Some(password);
            if !may_write(login.vault) {
                return;
            }
            if shown.is_exact && login.may_be_suggested {
                homes.push((login.account_id.clone(), login.vault.vault_id.clone()));
            }
            if is_same {
                changed.push(shown);
            }
        });
        let belongs_to = match looked {
            Ok(belongs_to) => belongs_to,
            Err(error) => return Answer::from(Err(error)),
        };
        let answer = if is_known {
            WhatToSave::Nothing
        } else if !changed.is_empty() {
            WhatToSave::Changed { logins: changed }
        } else {
            homes.dedup();
            let home = match homes.as_slice() {
                [home] => Some(home.clone()),
                _ => self.vault_for(page, preferred),
            };
            home.map_or(WhatToSave::Nothing, |(account_id, vault_id)| {
                WhatToSave::New {
                    account_id,
                    vault_id,
                }
            })
        };
        Answer {
            outcome: Ok(what_to_save(answer)),
            belongs_to,
        }
    }

    /// The only Vault whose name is in the address. Otherwise one that nobody else is in: the one that was
    /// used last on this Device, or the one that came with the Account. An app has no address.
    pub(super) fn vault_for(
        &self,
        page: Option<&Url>,
        preferred: Option<&AccountId>,
    ) -> Option<(AccountId, String)> {
        let mut accounts = self.unlocked_accounts();
        accounts.sort_by_key(|id| (Some(id) != preferred, id.as_str().to_owned()));
        let mut suggestions = VaultSuggestions::default();
        for account_id in accounts {
            if let Some(session) = self.opened(&account_id) {
                suggestions.include(&account_id, &session.shown(), page);
            }
        }
        suggestions.preferred()
    }

    pub(super) fn find_logins(&self, address: &str) -> Answer {
        self.logins_in(address, |_| true)
    }

    pub(super) fn logins_in(
        &self,
        address: &str,
        approved: impl Fn(&changes::AccountScope) -> bool,
    ) -> Answer {
        let mut fitting = Vec::new();
        let mut similar = Vec::new();
        // A page that is no website simply has no login.
        let page = page(address);
        let is_port_open = self.leaves_port_open(address);
        let mut same_host = Vec::new();
        let looked = self.each_login(|login| {
            if !approved(login.scope) || !login.may_be_offered {
                return;
            }
            let Some(page) = &page else { return };
            let found = |address, is_exact| Found {
                login: login.for_page(page, address, is_exact),
                used: login.used,
            };
            let fitting_address = login.best_address(page).filter(|_| !is_port_open);
            if let Some((fit, address)) = fitting_address {
                fitting.push(found(address, fit == Fit::Exact));
                return;
            }
            let mut addresses = login.addresses();
            if let Some(address) = addresses.find(|address| has_same_host(address, page)) {
                same_host.push(found(address, false));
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
        same_host.retain(|_| fitting.is_empty());
        similar.sort_by_cached_key(|(likeness, found)| (*likeness, order(found)));
        let similar = similar.into_iter().next().filter(|_| fitting.is_empty());
        let logins = LoginsForPage {
            logins: in_order(fitting),
            similar: similar.map(|(likeness, found)| SimilarLogin {
                login: found.login,
                is_suspicious: likeness == Likeness::Similar,
            }),
            is_port_open,
            same_host: in_order(same_host),
        };
        Answer {
            outcome: Ok(RuntimeResponse::LoginsFound { logins }),
            belongs_to,
        }
    }
}
