//! A server can ask who somebody is before it shows a page. It gets only a Login for exactly this host and
//! port. Where somebody wants to be signed in by itself is remembered on this Device only and sealed.
use super::logins::{is_here, values_of};
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::{
    protocol::{PageValue, ServerLogins, ServerSignIn, VaultPlace},
    websites::{self, has_encryption, is_same_server},
};
use serde::{Deserialize, Serialize};
use url::Url;

const KIND: &str = "server_sign_ins";
const MOST: usize = 500;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Own {
    website: String,
    item_id: String,
}

fn open(state: &AccountState, keys: &VaultKeyMaterial) -> Vec<Own> {
    sealed_notes::open(state, keys, KIND, state.server_sign_ins.as_ref())
}

fn no_server() -> RuntimeError {
    RuntimeError::new(
        RuntimeErrorCode::AccessDenied,
        "this Login is not for this server",
    )
}

impl Runtime {
    pub(super) fn find_server_logins(
        &self,
        address: &str,
        preferred: Option<&AccountId>,
    ) -> Answer {
        let page = websites::page(address);
        let mut logins = Vec::new();
        let looked = self.each_login(|login| {
            let Some(page) = &page else { return };
            let mut addresses = login.addresses();
            if let Some(address) = addresses.find(|address| is_same_server(address, page)) {
                logins.push((login.used, login.for_page(page, address, true)));
            }
        });
        let belongs_to = match looked {
            Ok(belongs_to) => belongs_to,
            Err(error) => return Answer::from(Err(error)),
        };
        logins.sort_by(|(one_used, one), (other_used, other)| {
            let name = |login: &crate::protocol::LoginForPage| login.user_name.to_lowercase();
            other_used
                .cmp(one_used)
                .then_with(|| name(one).cmp(&name(other)))
                .then_with(|| one.item_id.cmp(&other.item_id))
        });
        let logins: Vec<_> = logins.into_iter().map(|(_, login)| login).collect();
        let own = page.as_ref().and_then(|page| self.own_sign_in(page));
        let own = own.filter(|own| {
            logins
                .iter()
                .any(|login| login.account_id == own.account_id && login.item_id == own.item_id)
        });
        let place = page.and_then(|page| self.vault_for(Some(&page), preferred));
        let answer = ServerLogins {
            logins,
            own,
            place: place.map(|(account_id, vault_id)| VaultPlace {
                account_id,
                vault_id,
            }),
        };
        Answer {
            outcome: Ok(RuntimeResponse::ServerLogins { answer }),
            belongs_to,
        }
    }

    /// Without encryption nothing goes by itself, whatever somebody wanted before.
    fn own_sign_in(&self, page: &Url) -> Option<ServerSignIn> {
        if !has_encryption(page) {
            return None;
        }
        let website = websites::website(page);
        self.unlocked_accounts().into_iter().find_map(|account_id| {
            let session = self.opened(&account_id)?;
            let state = self.require_snapshot(&account_id).ok()?;
            let own = open(&state, &session.keys);
            let own = own.into_iter().find(|own| own.website == website)?;
            Some(ServerSignIn {
                account_id,
                website: own.website,
                item_id: own.item_id,
            })
        })
    }

    pub(super) async fn use_server_login(
        &self,
        session: &Session,
        account_id: AccountId,
        item_id: String,
        address: &str,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let page = websites::page(address).ok_or_else(no_server)?;
        let values = {
            let shown = session.shown();
            let mut items = shown.items.iter().filter(|item| is_here(item));
            let item = items.find(|item| item.item_id == item_id);
            let item = item.ok_or_else(no_server)?;
            let crate::PublicItemDraft::Login(login) = &item.data else {
                return Err(no_server());
            };
            let mut addresses = login.url.iter().chain(&login.urls);
            if !addresses.any(|address| is_same_server(address, &page)) {
                return Err(no_server());
            }
            let wanted = [PageValue::UserName, PageValue::Password];
            values_of(&shown, session, item, &wanted, self.moment()?.clock_ms)
        };
        let _ = self.note_item_used(account_id, &item_id).await;
        Ok(RuntimeResponse::FilledIn {
            values,
            has_more: false,
        })
    }

    pub(super) async fn set_server_sign_in(
        &self,
        session: &Session,
        address: &str,
        item_id: Option<String>,
        guard: Option<&crate::ItemEditGuard>,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let page = websites::page(address).ok_or_else(no_server)?;
        if item_id.is_some() && !has_encryption(&page) {
            return Err(no_server());
        }
        let website = websites::website(&page);
        self.change_account(&session.scope, |state| {
            if let Some(guard) = guard {
                let current = state.current_item(&guard.item_id);
                if create::edit_conflict(state, &session.keys, current.as_ref(), guard)?.is_some() {
                    return Err(no_server());
                }
            }
            let mut own = open(state, &session.keys);
            own.retain(|own| own.website != website);
            if let Some(item_id) = &item_id {
                let website = website.clone();
                let item_id = item_id.clone();
                own.insert(0, Own { website, item_id });
                own.truncate(MOST);
            }
            state.server_sign_ins = Some(sealed_notes::seal(state, &session.keys, KIND, &own)?);
            Ok(())
        })
        .await?;
        Ok(RuntimeResponse::Noted)
    }

    pub(super) fn server_sign_ins(
        &self,
        session: &Session,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let account_id = &session.scope.account_id;
        let state = self.require_snapshot(account_id)?;
        let own = open(&state, &session.keys).into_iter();
        let own = own.map(|own| ServerSignIn {
            account_id: account_id.clone(),
            website: own.website,
            item_id: own.item_id,
        });
        Ok(RuntimeResponse::ServerSignIns { own: own.collect() })
    }
}
