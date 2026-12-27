//! The fields that somebody showed at a page, because the page does not explain them. They are on this
//! Device only and sealed, because they say where somebody has a Login.
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::{protocol::ShownForm, websites};
use serde::{Deserialize, Serialize};
use url::Url;

const KIND: &str = "shown_forms";
const MOST_PAGES: usize = 100;
/// A sign-in can go through several forms at one address.
const MOST_FORMS: usize = 4;
const LONGEST_FORM: usize = 16_000;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Page {
    address: String,
    forms: Vec<ShownForm>,
}

fn open(state: &AccountState, keys: &VaultKeyMaterial) -> Vec<Page> {
    sealed_notes::open(state, keys, KIND, state.shown_forms.as_ref())
}

/// What stands behind the path can be anything, also something secret.
fn address_of(page: &Url) -> String {
    format!("{}{}", websites::website(page), page.path())
}

impl Runtime {
    pub(super) async fn note_shown_form(
        &self,
        session: &Session,
        address: &str,
        form: ShownForm,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let page = websites::page(address);
        let page = page.filter(|_| form.form.len() <= LONGEST_FORM);
        let page = page.ok_or_else(|| RuntimeError::invariant("this is no form of a website"))?;
        let address = address_of(&page);
        self.change_account(&session.scope, |state| {
            let mut pages = open(state, &session.keys);
            let known = pages.iter().position(|page| page.address == address);
            let known = known.map(|at| pages.remove(at).forms);
            let mut forms = known.unwrap_or_default();
            forms.retain(|known| known.form != form.form);
            forms.insert(0, form.clone());
            forms.truncate(MOST_FORMS);
            let address = address.clone();
            pages.insert(0, Page { address, forms });
            pages.truncate(MOST_PAGES);
            state.shown_forms = Some(sealed_notes::seal(state, &session.keys, KIND, &pages)?);
            Ok(())
        })
        .await?;
        Ok(RuntimeResponse::Noted)
    }

    /// From every open Account, because the page does not know yet whose Login it gets.
    pub(super) fn shown_forms(&self, address: &str) -> Result<RuntimeResponse, RuntimeError> {
        self.forms_from(address, self.unlocked_accounts())
    }

    pub(super) fn forms_from(
        &self,
        address: &str,
        accounts: Vec<AccountId>,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.ensure_open()?;
        let address = websites::page(address).map(|page| address_of(&page));
        let accounts = accounts.into_iter();
        let forms = accounts.filter_map(|account_id| {
            let session = self.opened(&account_id)?;
            let state = self.require_snapshot(&account_id).ok()?;
            let mut pages = open(&state, &session.keys).into_iter();
            let page = pages.find(|page| Some(&page.address) == address.as_ref())?;
            Some(page.forms)
        });
        Ok(RuntimeResponse::ShownForms {
            forms: forms.flatten().collect(),
        })
    }
}
