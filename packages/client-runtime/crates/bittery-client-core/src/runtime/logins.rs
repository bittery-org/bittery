//! Which Logins belong to the page that somebody looks at. The rules are in `websites.rs`.
use super::*;
use crate::{
    protocol::{
        LoginForPage, LoginValue, LoginValues, LoginsForPage, PublicItemDraft, PublicLoginItemData,
        SimilarLogin,
    },
    websites::{fit, likeness, loses_encryption, page, Fit, Likeness},
    TotpAlgorithm, TotpDigits, VaultProjection, VaultProjectionRole,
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

fn not_here() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AccessDenied,
        "this Login does not belong to the page",
    )
}

/// `None` for a damaged key. The rest of the Login is filled in all the same.
fn one_time_code(login: &PublicLoginItemData, now_ms: u64) -> Option<String> {
    let algorithm = match login.totp_algorithm.unwrap_or(TotpAlgorithm::Sha1) {
        TotpAlgorithm::Sha1 => "SHA1",
        TotpAlgorithm::Sha256 => "SHA256",
        TotpAlgorithm::Sha512 => "SHA512",
    };
    let digits = match login.totp_digits.unwrap_or(TotpDigits::Six) {
        TotpDigits::Six => 6,
        TotpDigits::Seven => 7,
        TotpDigits::Eight => 8,
    };
    let period = u64::from(login.totp_period.unwrap_or(30));
    let secret = login.totp_secret.as_deref()?;
    let seconds = now_ms / 1_000;
    bittery_crypto_core::totp::generate_totp_at(secret, algorithm, digits, period, seconds).ok()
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

    /// The host has the choice of a person. Whether the Login belongs to the page is decided here.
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
        } = request
        else {
            unreachable!("only this request fills in")
        };
        let page = page(&address).ok_or_else(not_here)?;
        let values = {
            let shown = session.shown();
            let mut items = shown.items.iter().filter(|item| is_here(item));
            let item = items.find(|item| item.item_id == item_id);
            let Some(PublicItemDraft::Login(login)) = item.map(|item| &item.data) else {
                return Err(not_here());
            };
            let mut addresses = login.url.iter().chain(&login.urls);
            if !is_foreign && !addresses.any(|address| fit(address, &page).is_some()) {
                return Err(not_here());
            }
            let now_ms = self.clock.now_ms()?;
            let wants = |value| wanted.contains(&value);
            LoginValues {
                user_name: login
                    .username
                    .clone()
                    .filter(|_| wants(LoginValue::UserName)),
                password: login
                    .password
                    .clone()
                    .filter(|_| wants(LoginValue::Password)),
                one_time_code: match wants(LoginValue::OneTimeCode) {
                    true => one_time_code(login, now_ms),
                    false => None,
                },
            }
        };
        let _ = self.note_item_used(account_id, &item_id).await;
        Ok(RuntimeResponse::FilledIn { values })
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
