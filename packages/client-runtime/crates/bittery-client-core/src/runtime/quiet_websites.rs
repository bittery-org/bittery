//! The websites where somebody never wants to be asked whether to save a login. They are on this Device
//! only and sealed, because they say where somebody is.
use super::vault_key::VaultKeyMaterial;
use super::*;
use crate::websites;
use url::Url;

const KIND: &str = "quiet_websites";
const MOST: usize = 500;

fn open(state: &AccountState, keys: &VaultKeyMaterial) -> Vec<String> {
    sealed_notes::open(state, keys, KIND, state.quiet_websites.as_ref())
}

impl Runtime {
    /// The icons come from the Server, which learns the names of the websites that way.
    pub(super) async fn set_website_icons(
        &self,
        session: &Session,
        is_on: bool,
    ) -> Result<RuntimeResponse, RuntimeError> {
        self.change_account(&session.scope, |state| {
            state.hides_website_icons = !is_on;
            Ok(())
        })
        .await?;
        Ok(RuntimeResponse::Noted)
    }

    pub(super) async fn set_quiet_website(
        &self,
        session: &Session,
        address: &str,
        is_quiet: bool,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let page = websites::page(address);
        let page = page.ok_or_else(|| RuntimeError::invariant("this is no website"))?;
        let website = websites::website(&page);
        self.change_account(&session.scope, |state| {
            let mut websites = open(state, &session.keys);
            websites.retain(|known| *known != website);
            if is_quiet {
                websites.insert(0, website.clone());
                websites.truncate(MOST);
            }
            state.quiet_websites = Some(sealed_notes::seal(state, &session.keys, KIND, &websites)?);
            Ok(())
        })
        .await?;
        Ok(RuntimeResponse::Noted)
    }

    pub(super) fn quiet_websites(
        &self,
        session: &Session,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let state = self.require_snapshot(&session.scope.account_id)?;
        let websites = open(&state, &session.keys);
        Ok(RuntimeResponse::QuietWebsites { websites })
    }

    /// Whether somebody said so in any open Account.
    pub(super) fn is_quiet(&self, page: &Url) -> bool {
        let website = websites::website(page);
        self.unlocked_accounts().iter().any(|account_id| {
            let session = self.opened(account_id);
            let state = self.require_snapshot(account_id).ok();
            session
                .zip(state)
                .is_some_and(|(session, state)| open(&state, &session.keys).contains(&website))
        })
    }
}
