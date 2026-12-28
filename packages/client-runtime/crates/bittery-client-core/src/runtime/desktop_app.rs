//! Browser approval lives beside the Account it covers. The Extension never opens a Session.
use super::*;
use crate::{
    platform_storage::BrowserApprovalsDocument,
    protocol::{BrowserPasskeyChoice, NewPasskey, PasskeyPlace},
    websites, BrowserAction, BrowserAnswer, BrowserPage, BrowserPasskey, SavePlace, SecretString,
};
mod panel;
use sha2::{Digest, Sha256};

pub enum PersonProof {
    MasterPassword(SecretString),
    Biometrics { prompt_message: String },
}

/// The Account generations for which the person has proved presence, on this connection only.
pub struct BrowserGrant {
    scopes: Vec<changes::AccountScope>,
    password_checked: bool,
}

/// The approval is durable. A choice only lasts for this particular unlock.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct BrowserAccess {
    generation: u64,
    locked: Vec<AccountId>,
    open: Vec<changes::AccountScope>,
}

impl BrowserAccess {
    pub fn approved(&self) -> bool {
        !self.open.is_empty() || !self.locked.is_empty()
    }

    pub fn locked_accounts(&self) -> &[AccountId] {
        &self.locked
    }
}

fn denied() -> RuntimeError {
    RuntimeError::new(RuntimeErrorCode::AccessDenied, "Browser action unavailable")
}

/// The host controls the loopback socket. Core decides which local installations
/// can resume a saved choice and when it must be withdrawn.
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
pub trait DesktopPublication: crate::ports::HostPort {
    async fn resume(&self, local_accounts: &[AccountId]);
    async fn withdraw(&self, removed: Option<&AccountId>);
}

impl Access {
    fn local_accounts(&self) -> impl Iterator<Item = &AccountId> {
        self.accounts.iter().filter_map(|(id, account)| {
            let identity = account.identity.as_ref()?;
            (!account.is_leaving
                && account.waiting_reason != Some(AccountWaitingReason::AccountDeleted)
                && identity.server_url == crate::LOCAL_ORIGIN)
                .then_some(id)
        })
    }
}

impl Runtime {
    /// Desktop checks retirement before enabling either host and after opening
    /// a restored Server. The Accounts and their Operations stay on the Device.
    pub fn set_local_server_retired(&self, retired: bool) {
        self.access().local_server_retired = retired;
    }

    /// Opening a setup page is not a lasting choice. Only an Account here needs a Server at startup.
    pub fn has_local_account(&self) -> bool {
        self.access().local_accounts().next().is_some()
    }

    /// Reconnecting on the former host leaves the locked copy in place.
    /// Matching the User ID only dismisses a reminder. It never grants access.
    pub fn needs_move_reminder(&self) -> bool {
        let access = self.access();
        let mut local = access.local_accounts();
        local.any(|id| {
            let Some(old) = self.replica.snapshot(id) else {
                return true;
            };
            !access.accounts.iter().any(|(other, account)| {
                account
                    .identity
                    .as_ref()
                    .is_some_and(|identity| identity.server_url != crate::LOCAL_ORIGIN)
                    && self
                        .replica
                        .snapshot(other)
                        .is_some_and(|new| new.user_id == old.user_id)
            })
        })
    }

    /// Serialize startup with removal. Unlike a window observation this host
    /// stays attached across a Device Wipe and a subsequent new setup.
    pub async fn install_desktop_publication(
        &self,
        links: Arc<dyn DesktopPublication>,
    ) -> Result<(), RuntimeError> {
        let _catalog = self.catalog().await;
        self.ensure_open()?;
        let accounts = {
            let mut access = self.access();
            session::require_staying(&access, None)?;
            access.publication = Some(links.clone());
            access.local_accounts().cloned().collect::<Vec<_>>()
        };
        links.resume(&accounts).await;
        Ok(())
    }

    pub(super) async fn withdraw_publication(&self, scope: &TeardownScope) {
        let links = self.access().publication.clone();
        if let Some(links) = links {
            let account = match scope {
                TeardownScope::Device => None,
                TeardownScope::Account { account_id } => Some(account_id),
            };
            links.withdraw(account).await;
        }
    }

    /// Publishing an address changes where every person's links go. Prove presence
    /// on the named local Account and finish the change within this unlock.
    pub async fn publish_outside_links<T>(
        &self,
        id: &AccountId,
        password: SecretString,
        publish: impl std::future::Future<Output = T>,
    ) -> Result<T, RuntimeError> {
        self.evaluate_inactivity().await?;
        let session = self.session(id)?;
        if !self.access().local_accounts().any(|local| local == id) {
            return Err(RuntimeError::new(
                RuntimeErrorCode::AccessDenied,
                "Choose an Account on this computer",
            ));
        }
        let cancel = RequestCancellation::new();
        session
            .alive
            .run(&cancel, self.require_password(&session, &password))
            .await?;
        session
            .alive
            .run(&cancel, async { Ok(publish.await) })
            .await
    }

    /// Every local Account, including locked Accounts and rejected Operations. Unknown means stop.
    fn local_accounts_for_move(access: &Access) -> Vec<AccountId> {
        access
            .accounts
            .iter()
            .filter(|(_, account)| {
                account
                    .identity
                    .as_ref()
                    .is_some_and(|identity| identity.server_url == crate::LOCAL_ORIGIN)
            })
            .map(|(id, _)| id.clone())
            .collect()
    }

    fn changes_before_move(&self, accounts: &[AccountId]) -> Option<u32> {
        if accounts.is_empty() {
            return None;
        }
        accounts.iter().try_fold(0_u32, |total, id| {
            let state = self.replica.snapshot(id)?;
            // Availability must not reveal whether a hidden Vault has pending work.
            if state.is_travelling() {
                return None;
            }
            let unresolved = state
                .operations
                .values()
                .filter(|op| !op.applied || op.rejected.is_some())
                .count();
            Some(
                total
                    .saturating_add(u32::try_from(unresolved).ok()?)
                    .saturating_add(state.lost_changes),
            )
        })
    }

    /// Only an open Account on this computer may show a code or allow a network.
    pub fn local_account_is_open(&self) -> bool {
        let access = self.access();
        access.accounts.iter().any(|(id, account)| {
            account
                .identity
                .as_ref()
                .is_some_and(|identity| identity.server_url == crate::LOCAL_ORIGIN)
                && access.session(id).is_some()
        })
    }

    pub fn is_local_account(&self, id: &AccountId) -> bool {
        Self::local_accounts_for_move(&self.access()).contains(id)
    }

    pub fn pending_local_changes(&self) -> Option<u32> {
        self.pending_local_changes_in(&self.access())
    }

    pub(super) fn pending_local_changes_in(&self, access: &Access) -> Option<u32> {
        self.changes_before_move(&Self::local_accounts_for_move(access))
    }

    /// The final check happens *after* the same barrier as Quit. An accepted edit from a
    /// second window or the browser cannot slip between this check and the last dump.
    pub async fn close_for_server_move(&self) -> bool {
        let accounts = Self::local_accounts_for_move(&self.access());
        self.close().await;
        self.changes_before_move(&accounts) == Some(0)
    }

    pub async fn lock_everything(&self) -> Result<(), RuntimeError> {
        self.end_window(false).await
    }

    /// The tray replaces the window. An approval keeps an already open Account available
    /// until its normal inactivity deadline. A pending unlock or first signup still ends.
    pub async fn close_desktop_window(&self) -> Result<(), RuntimeError> {
        self.end_window(true).await
    }

    async fn end_window(&self, keep_approved: bool) -> Result<(), RuntimeError> {
        let (accounts, signing_in, generation) = {
            let mut access = self.access();
            let ended = access.end_sign_ins();
            let accounts: Vec<_> = access
                .accounts
                .keys()
                .map(|id| (id.clone(), access.session(id).map(|s| s.scope.clone())))
                .collect();
            (accounts, ended, access.browser_generation)
        };
        let mut lock = Vec::new();
        for (id, scope) in &accounts {
            if let Some(scope) = scope.as_ref().filter(|_| keep_approved) {
                let approved = self
                    .platform_storage
                    .load_browser_approvals(id, &scope.incarnation)
                    .await
                    .ok()
                    .flatten()
                    .is_some_and(|list| !list.profiles.is_empty());
                let access = self.access();
                if approved
                    && generation == access.browser_generation
                    && access.session(id).is_some_and(|s| s.scope == *scope)
                {
                    continue;
                }
            }
            lock.push(id);
        }
        let result = self.lock_all(&lock).await;
        signing_in.gone().await;
        result
    }

    /// The Desktop renderer can only answer the outstanding question. No profile credential or
    /// sealed material goes through it. This proof works offline.
    pub async fn approve_browser(
        &self,
        accounts: &[AccountId],
        proof: PersonProof,
    ) -> Result<BrowserGrant, RuntimeError> {
        self.evaluate_inactivity().await?;
        let first = accounts.first().ok_or_else(denied)?;
        let sessions = accounts
            .iter()
            .map(|id| self.session(id))
            .collect::<Result<Vec<_>, _>>()?;
        let session = &sessions[0];
        let password = matches!(proof, PersonProof::MasterPassword(_));
        let prove = async {
            match proof {
                PersonProof::MasterPassword(password) => {
                    self.require_password(session, &password).await
                }
                PersonProof::Biometrics { prompt_message } => {
                    self.prove_with_biometrics(first, &prompt_message).await
                }
            }
        };
        session
            .alive
            .run(&RequestCancellation::new(), prove)
            .await?;
        if sessions.iter().any(|session| session.alive.is_over()) {
            return Err(denied());
        }
        Ok(BrowserGrant {
            scopes: sessions
                .iter()
                .map(|session| session.scope.clone())
                .collect(),
            password_checked: password,
        })
    }

    /// Issued after consent and only to the same live native connection. A failed delivery leaves
    /// at most a digest for a random credential nobody has.
    pub async fn connect_browser(&self, grant: BrowserGrant) -> Result<SecretString, RuntimeError> {
        self.approve_profile(grant, None).await
    }

    /// Adding another Account must leave prior grants (including locked ones) intact.
    pub async fn approve_profile(
        &self,
        grant: BrowserGrant,
        prior: Option<&SecretString>,
    ) -> Result<SecretString, RuntimeError> {
        let profile = match prior {
            Some(token) if self.browser_access(token).await?.approved() => token.clone(),
            _ => SecretString::from(format!(
                "{}{}",
                bittery_crypto_core::generate_uuid(),
                bittery_crypto_core::generate_uuid()
            )),
        };
        let digest: [u8; 32] = Sha256::digest(profile.as_bytes()).into();
        for scope in &grant.scopes {
            let id = &scope.account_id;
            let _guard = self.storage_of(id).await?;
            let store = &self.platform_storage;
            let mut list = store
                .load_browser_approvals(id, &scope.incarnation)
                .await?
                .unwrap_or_else(|| {
                    BrowserApprovalsDocument::new(id.clone(), scope.incarnation.clone())
                });
            if list.profiles.contains(&digest) {
                continue;
            }
            if list.profiles.len() >= 64 || self.session(id)?.scope != *scope {
                return Err(denied());
            }
            list.profiles.push(digest);
            store.store_browser_approvals(&list).await?;
        }
        for scope in grant.scopes {
            if self.session(&scope.account_id)?.scope != scope {
                return Err(denied());
            }
        }
        Ok(profile)
    }

    pub async fn forget_browsers(&self) -> Result<(), RuntimeError> {
        self.access().browser_generation += 1;
        for state in self.replica.snapshots() {
            let _guard = self.storage_of(&state.account_id).await?;
            self.platform_storage
                .remove_browser_approvals(&state.account_id, &state.incarnation)
                .await?;
        }
        Ok(())
    }

    pub async fn browser_access(
        &self,
        profile: &SecretString,
    ) -> Result<BrowserAccess, RuntimeError> {
        self.ensure_open()?;
        let digest: [u8; 32] = Sha256::digest(profile.as_bytes()).into();
        let mut result = BrowserAccess {
            generation: self.access().browser_generation,
            ..Default::default()
        };
        for state in self.replica.snapshots() {
            let id = &state.account_id;
            if self.access().retired_local_account(id) {
                continue;
            }
            let _guard = self.storage_of(id).await?;
            let list = self
                .platform_storage
                .load_browser_approvals(id, &state.incarnation)
                .await?;
            if !list.is_some_and(|list| list.profiles.contains(&digest)) {
                continue;
            }
            let access = self.access();
            let Some(account) = access.accounts.get(id) else {
                continue;
            };
            if account.state() == AccountAccessState::Locked {
                result.locked.push(id.clone());
            }
            if let Some(session) = access
                .session(id)
                .filter(|s| s.scope.incarnation == state.incarnation)
            {
                result.open.push(session.scope.clone());
            }
        }
        Ok(result)
    }

    /// Only approved, currently open Accounts can be named to a browser.
    pub fn browser_accounts(&self, allowed: &BrowserAccess) -> Vec<crate::BrowserAccount> {
        let access = self.access();
        if allowed.generation != access.browser_generation {
            return Vec::new();
        }
        allowed
            .open
            .iter()
            .filter_map(|scope| {
                let id = &scope.account_id;
                if access.session(id)?.scope != *scope {
                    return None;
                }
                let label = access
                    .accounts
                    .get(id)?
                    .identity
                    .as_ref()
                    .map(|identity| identity.email.clone());
                Some(crate::BrowserAccount {
                    account_id: id.clone(),
                    label,
                    offline: self
                        .require_snapshot(id)
                        .ok()
                        .and_then(|state| access.accounts.get(id)?.contact.offline(&state)),
                })
            })
            .collect()
    }

    pub fn browser_still_open(&self, allowed: &BrowserAccess, id: &AccountId) -> bool {
        let access = self.access();
        allowed.generation == access.browser_generation
            && access
                .session(id)
                .is_some_and(|session| allowed.open.contains(&session.scope))
    }

    /// Hand off an answer while the same Session and the selected version are still current.
    /// The callback may serialize the answer but must never wait on the browser or call Core.
    pub fn release_browser_answer<T>(
        &self,
        allowed: &BrowserAccess,
        id: &AccountId,
        guard: Option<&crate::ItemEditGuard>,
        release: impl FnOnce(bool) -> T,
    ) -> T {
        let access = self.access();
        let Some(session) = access.session(id).filter(|session| {
            allowed.generation == access.browser_generation && allowed.open.contains(&session.scope)
        }) else {
            return release(false);
        };
        let Some(guard) = guard else {
            return release(true);
        };
        let shown = session.shown();
        let current = shown
            .items
            .iter()
            .any(|it| it.edit_guard.as_ref() == Some(guard) && logins::is_here(it));
        release(current)
    }

    pub async fn browser_action(
        &self,
        allowed: &BrowserAccess,
        id: AccountId,
        page: BrowserPage,
        action: BrowserAction,
        proof: Option<BrowserGrant>,
        cancel: RequestCancellation,
    ) -> Result<BrowserAnswer, RuntimeError> {
        if cancel.is_cancelled() || !self.browser_still_open(allowed, &id) {
            return Err(denied());
        }
        if matches!(
            action,
            BrowserAction::Browse { .. }
                | BrowserAction::FindServerLogins
                | BrowserAction::FindShownForms { .. }
                | BrowserAction::WasGenerated { .. }
                | BrowserAction::Passkeys { .. }
                | BrowserAction::SavePlaces { .. }
        ) {
            self.evaluate_inactivity().await?;
        } else {
            self.note_use_in_extension().await?;
        }
        let session = self.session(&id)?;
        let site = websites::page(&page.origin);
        if allowed.generation != self.access().browser_generation
            || !allowed.open.contains(&session.scope)
            || page.frame_id != 0
            || page.document_id.is_empty()
            || (!page.origin.is_empty()
                && site.as_ref().map(websites::website).as_ref() != Some(&page.origin))
            || cancel.is_cancelled()
        {
            return Err(denied());
        }
        let transfers = session.transfers();
        let selected = action.selected_item().cloned();
        let acting = async {
            if action.for_panel() {
                return self
                    .browser_panel(&session, allowed, &page, action, &cancel)
                    .await;
            }
            self.act_for_page(&session, &page.origin, action, proof, &cancel)
                .await
        };
        // Local writes check cancellation before dispatch and after durable acceptance.
        // Dropping one between those checks would leave Desktop unaware of its own commit.
        let mut acting = std::pin::pin!(acting);
        let answer = tokio::select! {
            biased;
            () = session.alive.over() => None,
            () = transfers.over() => None,
            result = &mut acting => Some(result),
        };
        let Some(answer) = answer else {
            cancel.cancel();
            let _ = acting.await;
            return Err(denied());
        };
        if session.alive.is_over()
            || transfers.is_over()
            || cancel.is_cancelled()
            || !self.browser_still_open(allowed, &id)
        {
            return Err(denied());
        }
        if answer
            .as_ref()
            .is_ok_and(BrowserAnswer::reads_selected_item)
            && !self.release_browser_answer(allowed, &id, selected.as_ref(), |current| current)
        {
            return Err(denied());
        }
        answer
    }

    async fn act_for_page(
        &self,
        session: &Session,
        origin: &str,
        action: BrowserAction,
        proof: Option<BrowserGrant>,
        cancel: &RequestCancellation,
    ) -> Result<BrowserAnswer, RuntimeError> {
        let id = session.scope.account_id.clone();
        let site = websites::page(origin).ok_or_else(denied)?;
        let answer = match action {
            BrowserAction::SavePlaces {
                submitted_origin,
                user_name,
                password,
            } => {
                if !save_site(&submitted_origin, &site) {
                    return Ok(BrowserAnswer::Elsewhere);
                }
                let site = websites::page(&submitted_origin).ok_or_else(denied)?;
                if matches!(self.quiet_websites(session)?,RuntimeResponse::QuietWebsites{websites} if websites.iter().any(|w|w==&submitted_origin))
                {
                    return Ok(BrowserAnswer::Places {
                        places: vec![],
                        known: true,
                    });
                }
                let (places, known) = save_places(session, &site, &user_name, &password)?;
                BrowserAnswer::Places { places, known }
            }
            BrowserAction::Passkeys { question } => BrowserAnswer::Choices {
                choices: self.browser_choices(&id, origin, &question)?,
            },
            BrowserAction::ChoosePasskey { question, choice } => {
                let choice = *choice;
                if !self
                    .browser_choices(&id, origin, &question)?
                    .contains(&choice)
                {
                    return Err(denied());
                }
                let verified = proof.is_some_and(|grant| {
                    grant.password_checked
                        && grant.scopes.as_slice() == std::slice::from_ref(&session.scope)
                });
                if question.needs_verification() && !verified {
                    return Err(denied());
                }
                let response = match question {
                    BrowserPasskey::Use {
                        challenge, rp_id, ..
                    } => {
                        let party = passkeys::party_of(origin, rp_id.as_deref())?;
                        let data = passkeys::ClientDataOf::core(false, &challenge, origin)?;
                        let which = (
                            choice
                                .place
                                .guard
                                .as_ref()
                                .ok_or_else(denied)?
                                .item_id
                                .as_str(),
                            choice.credential_id.as_deref().ok_or_else(denied)?,
                        );
                        self.sign_in_with_passkey(session, id, &party, which, data, verified)
                            .await?
                    }
                    BrowserPasskey::Create {
                        challenge,
                        rp_id,
                        rp_name,
                        user_id,
                        user_name,
                        user_display_name,
                        excluded,
                        ..
                    } => {
                        let place = match &choice.place.guard {
                            Some(guard) => PasskeyPlace::Login {
                                item_id: guard.item_id.clone(),
                            },
                            None => PasskeyPlace::NewLogin {
                                vault_id: choice.place.vault_id.clone(),
                            },
                        };
                        let asked = NewPasskey {
                            origin: origin.to_owned(),
                            challenge,
                            rp_id,
                            rp_name,
                            user_id,
                            user_name,
                            user_display_name,
                            excluded,
                            place,
                            master_password: None,
                        };
                        self.create_verified_passkey(
                            id,
                            asked,
                            verified,
                            cancel.clone(),
                            Some(choice.place),
                        )
                        .await?
                    }
                };
                match response {
                    RuntimeResponse::PasskeyCreated { created } => {
                        BrowserAnswer::Created { created }
                    }
                    RuntimeResponse::PasskeyUsed { assertion } => BrowserAnswer::Used { assertion },
                    RuntimeResponse::PasskeyExists => BrowserAnswer::Exists,
                    _ => return Err(denied()),
                }
            }
            _ => return Err(denied()),
        };
        Ok(answer)
    }
}

impl Runtime {
    fn browser_choices(
        &self,
        id: &AccountId,
        origin: &str,
        question: &BrowserPasskey,
    ) -> Result<Vec<BrowserPasskeyChoice>, RuntimeError> {
        let answer = match question {
            BrowserPasskey::Use { rp_id, allowed, .. } => {
                self.find_passkeys(origin, rp_id.as_deref(), allowed)
            }
            BrowserPasskey::Create {
                rp_id, user_name, ..
            } => self.find_passkey_places(origin, rp_id.as_deref(), user_name),
        };
        let RuntimeResponse::PasskeyChoices { choices } = answer.outcome? else {
            return Err(denied());
        };
        let session = self.session(id)?;
        let shown = session.shown();
        let site = websites::page(origin).ok_or_else(denied)?;
        let creating = matches!(question, BrowserPasskey::Create { .. });
        let mut result = Vec::new();
        for choice in choices
            .into_iter()
            .filter(|choice| &choice.account_id == id)
        {
            let Some(vault) = shown
                .vaults
                .list
                .iter()
                .find(|vault| vault.vault_id == choice.vault_id)
            else {
                continue;
            };
            if creating && !can_save(vault) {
                continue;
            }
            let guard = if let Some(item_id) = choice.item_id {
                // A relying party may cover subdomains. A password Login may only be
                // offered as a destination for a new Passkey on its exact site.
                let Some(item) = shown.items.iter().find(|item| {
                    item.item_id == item_id
                        && item.vault_id == vault.vault_id
                        && logins::is_here(item)
                }) else {
                    continue;
                };
                if creating && !belongs(item, &site) {
                    continue;
                }
                let Some(guard) = item.edit_guard.clone() else {
                    continue;
                };
                Some(guard)
            } else {
                None
            };
            result.push(BrowserPasskeyChoice {
                account_id: choice.account_id,
                credential_id: choice.credential_id,
                place: SavePlace {
                    guard,
                    user_name: choice.user_name,
                    title: choice.title,
                    vault_id: choice.vault_id,
                    vault_name: choice.vault_name,
                    color: vault.color,
                    icon: vault.icon.clone(),
                    shared: vault.vault_type == crate::protocol::VaultProjectionType::Team
                        || vault.members.iter().any(|member| !member.is_you),
                },
            });
        }
        Ok(result)
    }
}

fn here(site: &url::Url, address: &str) -> bool {
    websites::is_same_server(address, site)
        && !websites::loses_encryption(address, site)
        && websites::page(address).is_none_or(|saved| saved.origin() == site.origin())
}

fn belongs(item: &crate::ItemProjection, site: &url::Url) -> bool {
    let crate::PublicItemDraft::Login(login) = &item.data else {
        return false;
    };
    logins::is_here(item)
        && login
            .url
            .iter()
            .chain(&login.urls)
            .any(|address| here(site, address))
}

// A related site can lead to a save offer. A fill, a Passkey and HTTP
// authentication each have their own, stricter checks before releasing data.
fn save_site(address: &str, site: &url::Url) -> bool {
    websites::fit(address, site).is_some() && !websites::loses_encryption(address, site)
}

fn save_fit(item: &crate::ItemProjection, site: &url::Url) -> Option<websites::Fit> {
    let crate::PublicItemDraft::Login(login) = &item.data else {
        return None;
    };
    login
        .url
        .iter()
        .chain(&login.urls)
        .filter(|address| !websites::loses_encryption(address, site))
        .filter_map(|address| websites::fit(address, site))
        .min()
}

fn same_name(entered: &str, saved: Option<&str>) -> bool {
    entered.is_empty()
        || entered.trim().to_lowercase() == saved.unwrap_or_default().trim().to_lowercase()
}

fn can_save(vault: &crate::VaultProjection) -> bool {
    vault.role != crate::server_contract::VaultRole::ReadOnly && vault.unconfirmed_key_id.is_none()
}

fn save_places(
    session: &Session,
    site: &url::Url,
    name: &str,
    password: &str,
) -> Result<(Vec<SavePlace>, bool), RuntimeError> {
    if password.is_empty() || password.len() > 4096 || name.len() > 1024 {
        return Err(denied());
    }
    let shown = session.shown();
    let mut updates = Vec::new();
    let mut new = Vec::new();
    let mut neighbours = std::collections::BTreeSet::new();
    for vault in &shown.vaults.list {
        let can_write = can_save(vault);
        let place = SavePlace {
            vault_id: vault.vault_id.clone(),
            vault_name: vault.name.clone(),
            color: vault.color,
            icon: vault.icon.clone(),
            shared: vault.vault_type == crate::protocol::VaultProjectionType::Team
                || vault.members.iter().any(|m| !m.is_you),
            guard: None,
            user_name: name.to_owned(),
            title: site.host_str().ok_or_else(denied)?.into(),
        };
        for item in shown
            .items
            .iter()
            .filter(|item| item.vault_id == vault.vault_id && logins::is_here(item))
        {
            let crate::PublicItemDraft::Login(login) = &item.data else {
                continue;
            };
            let Some(fit) = save_fit(item, site) else {
                continue;
            };
            let may_be_suggested = shown.vaults.may_be_suggested(&vault.vault_id);
            if can_write && may_be_suggested && fit == websites::Fit::Exact {
                neighbours.insert(vault.vault_id.as_str());
            }
            if !same_name(name, login.username.as_deref()) {
                continue;
            }
            if login.password.as_deref() == Some(password) {
                return Ok((Vec::new(), true));
            }
            if can_write {
                let Some(guard) = item.edit_guard.clone() else {
                    continue;
                };
                updates.push(SavePlace {
                    guard: Some(guard),
                    user_name: login.username.clone().unwrap_or_default(),
                    title: login.title.clone(),
                    ..place.clone()
                });
            }
        }
        if can_write {
            new.push(place);
        }
    }
    let suggested = if neighbours.len() == 1 {
        neighbours.first().map(|name| name.to_string())
    } else {
        let mut suggestions = logins::VaultSuggestions::default();
        suggestions.include(&session.scope.account_id, &shown, Some(site));
        suggestions.preferred().map(|(_, vault)| vault)
    };
    new.sort_by_key(|place| (Some(&place.vault_id) != suggested.as_ref(), place.shared));
    updates.extend(new);
    Ok((updates, false))
}
