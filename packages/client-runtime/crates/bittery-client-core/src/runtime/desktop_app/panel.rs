//! The browser has separate commands for listing, revealing one value and editing one Login.
//! The wire format cannot name arbitrary Runtime requests or select another Account.
use super::*;
use crate::{
    protocol::{BrowserRow, BrowserVault, ItemCategory, ItemEditGuard, PublicItemDraft},
    BrowserAction as B, RuntimeRequest as R,
};

impl BrowserAction {
    pub(super) fn for_panel(&self) -> bool {
        !matches!(
            self,
            B::SavePlaces { .. } | B::Passkeys { .. } | B::ChoosePasskey { .. }
        )
    }

    pub fn selected_item(&self) -> Option<&ItemEditGuard> {
        match self {
            B::ChoosePasskey {
                question: BrowserPasskey::Use { .. },
                choice,
            } => choice.place.guard.as_ref(),
            B::SetServerSignIn { guard, .. } => guard.as_ref(),
            B::Details { guard }
            | B::EditLogin { guard }
            | B::FillFields { guard, .. }
            | B::ContinueFill { guard, .. }
            | B::UseServerLogin { guard }
            | B::ReadItemValue { guard, .. }
            | B::ItemTotp { guard }
            | B::ChangePassword { guard, .. }
            | B::UndoPassword { guard }
            | B::TrashItem { guard }
            | B::MoveItem { guard, .. }
            | B::SetLoginCode { guard, .. }
            | B::SetLoginAddress { guard, .. }
            | B::NoteItemUsed { guard } => Some(guard),
            _ => None,
        }
    }
}

impl BrowserAnswer {
    /// Changes create a new revision themselves. Reads must still match at serialization.
    pub fn reads_selected_item(&self) -> bool {
        matches!(
            self,
            Self::FilledIn { .. }
                | Self::Details { .. }
                | Self::LoginEditor { .. }
                | Self::ItemValueRead { .. }
                | Self::ItemTotp { .. }
                | Self::Used { .. }
        )
    }
}

impl Runtime {
    fn browser_rows(
        &self,
        session: &Session,
        logins: crate::protocol::LoginsForPage,
        query: Option<String>,
        vault_id: Option<String>,
        category: Option<ItemCategory>,
        include: Option<String>,
    ) -> Result<BrowserAnswer, RuntimeError> {
        let id = &session.scope.account_id;
        let mut hits = Vec::new();
        let opened_vault = vault_id
            .as_ref()
            .filter(|_| query.as_ref().is_some_and(|q| q.trim().is_empty()));
        if let Some(q) = query.filter(|q| !q.trim().is_empty()) {
            let RuntimeResponse::ItemsFound { found } =
                self.search_items(id, &q, vault_id.as_deref()).outcome?
            else {
                return Err(denied());
            };
            hits = found
                .here
                .iter()
                .chain(found.elsewhere.iter())
                .filter(|h| vault_id.as_ref().is_none_or(|v| v == &h.item.vault_id))
                .take(40)
                .map(|h| h.item.item_id.clone())
                .collect();
        }
        let stored = self.require_snapshot(id)?;
        let shown = session.shown();
        let titles = item_list::Titles::of(shown.items.iter());
        let mut available = shown
            .items
            .iter()
            .filter(|it| logins::is_here(it) && stored.vault(&it.vault_id).is_some())
            .collect::<Vec<_>>();
        available.sort_by_key(|it| std::cmp::Reverse(shown.notes.of_item(&it.item_id)));
        // The popup opens a Vault with an empty search box. Show its most recently used
        // Items first. Typing still searches the full Vault, including rows beyond this view.
        if let Some(vault) = opened_vault {
            hits = available
                .iter()
                .filter(|it| &it.vault_id == vault)
                .take(40)
                .map(|it| it.item_id.clone())
                .collect();
        }
        let mut wanted: std::collections::HashSet<&str> = logins
            .logins
            .iter()
            .chain(&logins.same_host)
            .map(|it| it.item_id.as_str())
            .collect();
        wanted.extend(hits.iter().map(String::as_str));
        wanted.extend(include.as_deref());
        // The rest is offered to the page. What the person searches for or opens is only shown.
        let offered = available.iter();
        let offered = offered.filter(|it| shown.vaults.is_confirmed(&it.vault_id));
        let offered: Vec<_> = offered.collect();
        wanted.extend(offered.iter().take(12).map(|it| it.item_id.as_str()));
        for kind in [ItemCategory::CreditCard, ItemCategory::Identity] {
            let limit = if category == Some(kind) { 20 } else { 3 };
            wanted.extend(
                offered
                    .iter()
                    .filter(|it| item_list::category(&it.data) == kind)
                    .take(limit)
                    .map(|it| it.item_id.as_str()),
            );
        }
        // A Vault's total includes Items outside the limited set of display rows.
        let mut counts = std::collections::HashMap::new();
        for item in &available {
            *counts.entry(&item.vault_id).or_insert(0_u32) += 1;
        }
        let rows = available
            .into_iter()
            .filter(|item| wanted.contains(item.item_id.as_str()))
            .filter_map(|it| {
                let (username, address) = match &it.data {
                    PublicItemDraft::Login(data) => (data.username.clone(), data.url.clone()),
                    _ => (None, None),
                };
                Some(BrowserRow {
                    item: titles.listed(it),
                    guard: it.edit_guard.clone()?,
                    username,
                    address,
                    used_at: shown.last_used.items.get(&it.item_id).cloned(),
                })
            })
            .collect();
        let vaults = shown
            .vaults
            .list
            .iter()
            .filter(|it| stored.vault(&it.vault_id).is_some())
            .map(|v| BrowserVault {
                vault_id: v.vault_id.clone(),
                name: v.name.clone(),
                short_form: v.short_form.clone(),
                color: v.color,
                vault_type: v.vault_type,
                icon: v.icon.clone(),
                role: v.role,
                unconfirmed_key_id: v.unconfirmed_key_id.clone(),
                people: v.members.len() as u32,
                item_count: counts.get(&v.vault_id).copied().unwrap_or_default(),
            })
            .collect();
        Ok(BrowserAnswer::Rows {
            hits,
            rows,
            vaults,
            logins,
        })
    }

    pub(super) async fn browser_panel(
        &self,
        session: &Session,
        allowed: &BrowserAccess,
        page: &BrowserPage,
        action: B,
        cancel: &RequestCancellation,
    ) -> Result<BrowserAnswer, RuntimeError> {
        let id = session.scope.account_id.clone();
        let origin = &page.origin;
        let address_matches = |address: &str| {
            websites::page(address).is_some_and(|url| websites::website(&url) == *origin)
        };
        if let Some(guard) = action.selected_item() {
            let shown = session.shown();
            let it = shown
                .items
                .iter()
                .find(|it| it.edit_guard.as_ref() == Some(guard) && logins::is_here(it))
                .ok_or_else(denied)?;
            if matches!(
                action,
                B::TrashItem { .. }
                    | B::MoveItem { .. }
                    | B::ChangePassword { .. }
                    | B::UndoPassword { .. }
                    | B::SetLoginCode { .. }
            ) && !matches!(it.data, PublicItemDraft::Login(_))
            {
                return Err(denied());
            }
            if matches!(action, B::ChangePassword { .. } | B::UndoPassword { .. })
                && save_fit(it, &websites::page(origin).ok_or_else(denied)?).is_none()
            {
                return Err(denied());
            }
            if matches!(
                action,
                B::SetLoginCode { .. } | B::UseServerLogin { .. } | B::SetServerSignIn { .. }
            ) && !belongs(it, &websites::page(origin).ok_or_else(denied)?)
            {
                return Err(denied());
            }
        }
        match &action {
            B::NoteShownForm { address, .. }
            | B::SetLoginAddress { address, .. }
            | B::FindShownForms { address }
            | B::SetServerSignIn {
                address,
                guard: Some(_),
            } if !address_matches(address) => return Err(denied()),
            B::SetQuietWebsite {
                address,
                is_quiet: true,
            } if !save_site(address, &websites::page(origin).ok_or_else(denied)?) => {
                return Err(denied())
            }
            _ => {}
        }
        let selected = action.selected_item().cloned();
        let request = match action {
            B::Browse {
                query,
                vault_id,
                category,
                include,
            } => {
                // Core ranks the matches across the approved Accounts before providing
                // just the rows belonging to this Account.
                let RuntimeResponse::LoginsFound { mut logins } = self
                    .logins_in(origin, |scope| allowed.open.contains(scope))
                    .outcome?
                else {
                    return Err(denied());
                };
                logins.logins.retain(|login| login.account_id == id);
                logins.same_host.retain(|login| login.account_id == id);
                logins.similar = logins.similar.filter(|it| it.login.account_id == id);
                return self.browser_rows(session, logins, query, vault_id, category, include);
            }
            B::Details { guard } => {
                let shown = session.shown();
                let mut data = shown
                    .items
                    .iter()
                    .find(|it| it.edit_guard.as_ref() == Some(&guard))
                    .ok_or_else(denied)?
                    .data
                    .clone();
                // Steps are read separately, only when revealed or copied. Never expose a stored seed.
                data.hide_totp_key();
                match &mut data {
                    PublicItemDraft::Login(login) => {
                        login.editable.password = None;
                        login.password_history.clear();
                    }
                    PublicItemDraft::SecureNote(note) => note.note.clear(),
                    PublicItemDraft::CreditCard(card) => {
                        card.card_number = None;
                        card.cvv = None;
                        card.totp_secret = None;
                    }
                    PublicItemDraft::Identity(_) | PublicItemDraft::Authenticator(_) => {}
                }
                return Ok(BrowserAnswer::Details {
                    data: Box::new(data),
                });
            }
            B::EditLogin { guard } => {
                let shown = session.shown();
                let it = shown
                    .items
                    .iter()
                    .find(|it| it.edit_guard.as_ref() == Some(&guard))
                    .ok_or_else(denied)?;
                let PublicItemDraft::Login(login) = &it.data else {
                    return Err(denied());
                };
                return Ok(BrowserAnswer::LoginEditor {
                    data: Box::new(login.editable.clone()),
                });
            }
            B::CreateLogin {
                data,
                vault_id,
                automatic,
            } => {
                return panel_answer(
                    self.accept_create_login_item(
                        id,
                        vault_id,
                        crate::ItemDraft::Login(data.into_private()),
                        automatic.then_some(origin.as_str()),
                        cancel.clone(),
                    )
                    .await?,
                );
            }
            B::UpdateLogin {
                guard,
                data,
                target_vault_id,
            } => {
                let mut data = data.into_private();
                if data.totp_secret.is_none()
                    && session
                        .shown()
                        .items
                        .iter()
                        .any(|it| it.edit_guard.as_ref() == Some(&guard) && it.has_totp)
                {
                    let RuntimeResponse::ItemTotpKey { key } =
                        self.item_totp_key(session, &guard.item_id)?
                    else {
                        return Err(denied());
                    };
                    data.totp_secret = Some(key.to_string());
                }
                R::UpdateItem {
                    account_id: id,
                    item_id: guard.item_id.clone(),
                    guard,
                    draft: crate::ItemDraft::Login(data),
                    target_vault_id,
                    removed_passkeys: vec![],
                }
            }
            B::FillFields {
                guard,
                wanted,
                shown_origin,
                confirmed_for,
                place,
            } => {
                if shown_origin != *origin
                    || confirmed_for.as_ref().is_some_and(|shown| shown != origin)
                {
                    return Err(denied());
                }
                let is_foreign = confirmed_for.is_some();
                if wanted.is_empty() || wanted.len() > 64 {
                    return Err(denied());
                }
                R::FillIn {
                    account_id: id,
                    item_id: guard.item_id,
                    address: origin.clone(),
                    is_foreign,
                    wanted,
                    place,
                }
            }
            B::ContinueFill {
                guard,
                place,
                wanted,
                user_name,
            } => {
                let answer = self.next_values(
                    session,
                    &place,
                    origin,
                    user_name.as_deref(),
                    &wanted,
                    Some(&guard),
                );
                if !matches!(answer, Ok(Some(_))) {
                    session.steps.end(&place);
                }
                return panel_answer(answer?.ok_or_else(denied)?);
            }
            B::FindServerLogins => {
                let RuntimeResponse::ServerLogins { mut answer } =
                    self.find_server_logins(origin, Some(&id)).outcome?
                else {
                    return Err(denied());
                };
                answer.logins.retain(|login| login.account_id == id);
                answer.own = answer.own.filter(|own| own.account_id == id);
                answer.place = answer.place.filter(|place| place.account_id == id);
                let shown = session.shown();
                let guards = answer
                    .logins
                    .iter()
                    .filter_map(|login| {
                        shown
                            .items
                            .iter()
                            .find(|it| it.item_id == login.item_id)?
                            .edit_guard
                            .clone()
                    })
                    .collect();
                return Ok(BrowserAnswer::ServerLogins { answer, guards });
            }
            B::UseServerLogin { guard } => R::UseServerLogin {
                account_id: id,
                item_id: guard.item_id,
                address: origin.clone(),
            },
            B::FindShownForms { address } => {
                return panel_answer(self.forms_from(&address, vec![id])?)
            }
            B::ChangePassword { guard, password } => R::SetLoginPassword {
                account_id: id,
                item_id: guard.item_id,
                password,
            },
            B::UndoPassword { guard } => {
                let password = {
                    let shown = session.shown();
                    let it = shown
                        .items
                        .iter()
                        .find(|it| it.edit_guard.as_ref() == Some(&guard))
                        .ok_or_else(denied)?;
                    let PublicItemDraft::Login(login) = &it.data else {
                        return Err(denied());
                    };
                    login
                        .password_history
                        .first()
                        .ok_or_else(denied)?
                        .password
                        .clone()
                };
                R::SetLoginPassword {
                    account_id: id,
                    item_id: guard.item_id,
                    password: password.into(),
                }
            }
            B::WasGenerated { password } => {
                let state = self.require_snapshot(&id)?;
                return Ok(BrowserAnswer::Generated {
                    matches: made_passwords::made_here(
                        &state,
                        session,
                        self.clock.now_ms()?,
                        origin,
                        &password,
                    ),
                });
            }
            B::MakePassword { recipe } => R::MakePassword { recipe },
            B::ReadQuietWebsites => R::ReadQuietWebsites { account_id: id },
            B::SetQuietWebsite { address, is_quiet } => R::SetQuietWebsite {
                account_id: id,
                address,
                is_quiet,
            },
            B::ReadServerSignIns => R::ReadServerSignIns { account_id: id },
            B::SetServerSignIn { address, guard } => {
                let item_id = guard.as_ref().map(|it| it.item_id.clone());
                return panel_answer(
                    self.set_server_sign_in(session, &address, item_id, guard.as_ref())
                        .await?,
                );
            }
            B::NoteMadePassword {
                password,
                address,
                waits_for,
            } => R::NoteMadePassword {
                account_id: id,
                password,
                address,
                waits_for,
            },
            B::ReadMadePasswords => R::ReadMadePasswords { account_id: id },
            B::ItemTotp { guard } => R::ItemTotp {
                account_id: id,
                item_id: guard.item_id,
            },
            B::NoteItemUsed { guard } => R::NoteItemUsed {
                account_id: id,
                item_id: guard.item_id,
            },
            B::ReadItemValue { guard, step } => R::ReadItemValue {
                account_id: id,
                item_id: guard.item_id,
                step,
            },
            B::ReadTotpLink { link } => R::ReadTotpLink { link },
            B::SuggestItemValues { vault_id, written } => R::SuggestItemValues {
                account_id: id,
                vault_id,
                written,
            },
            B::CountTwins {
                vault_id,
                category,
                title,
            } => R::CountTwins {
                account_id: id,
                vault_id,
                category,
                title,
            },
            B::RecordActivity => R::RecordActivity { account_id: id },
            B::CheckItemDraft { guard, data } => R::CheckItemDraft {
                account_id: id,
                guard,
                draft: crate::ItemDraft::Login(data.into_private()),
            },
            B::NoteShownForm { address, form } => R::NoteShownForm {
                account_id: id,
                address,
                form,
            },
            B::SetLoginAddress {
                guard,
                address,
                belongs,
            } => R::SetLoginAddress {
                account_id: id,
                item_id: guard.item_id,
                address,
                belongs,
            },
            B::TrashItem { guard } => R::TrashItem {
                account_id: id,
                item_id: guard.item_id,
            },
            B::MoveItem {
                guard,
                target_vault_id,
            } => R::MoveItem {
                account_id: id,
                item_id: guard.item_id,
                target_vault_id,
            },
            B::SetLoginCode { guard, link } => R::SetLoginCode {
                account_id: id,
                item_id: guard.item_id,
                link,
            },

            _ => return Err(denied()),
        };
        let request = if let Some(guard) = selected {
            match create::ItemChange::of(request) {
                Ok(change) => {
                    return panel_answer(
                        self.accept_item_change(change.for_browser(guard), cancel.clone())
                            .await?,
                    )
                }
                Err(read) => *read,
            }
        } else {
            request
        };
        panel_answer(self.request(request, cancel.clone()).await?)
    }
}

fn panel_answer(answer: RuntimeResponse) -> Result<BrowserAnswer, RuntimeError> {
    Ok(match answer {
        RuntimeResponse::Noted => BrowserAnswer::Noted,
        RuntimeResponse::PasswordMade { made } => BrowserAnswer::PasswordMade { made },
        RuntimeResponse::MadePasswords { passwords } => BrowserAnswer::MadePasswords { passwords },
        RuntimeResponse::ItemTotp { code } => BrowserAnswer::ItemTotp { code },
        RuntimeResponse::QuietWebsites { websites } => BrowserAnswer::QuietWebsites { websites },
        RuntimeResponse::ShownForms { forms } => BrowserAnswer::ShownForms { forms },
        RuntimeResponse::ServerSignIns { own } => BrowserAnswer::ServerSignIns { own },
        RuntimeResponse::FilledIn { values, has_more } => {
            BrowserAnswer::FilledIn { values, has_more }
        }
        RuntimeResponse::ItemValueRead { value } => BrowserAnswer::ItemValueRead { value },
        RuntimeResponse::ItemValuesSuggested { suggestions } => {
            BrowserAnswer::ItemValuesSuggested { suggestions }
        }
        RuntimeResponse::TotpLinkRead { setup } => BrowserAnswer::TotpLinkRead { setup },
        RuntimeResponse::TwinsCounted { count } => BrowserAnswer::TwinsCounted { count },
        RuntimeResponse::Accepted {
            operation_id,
            item_id,
            replica_revision,
        } => BrowserAnswer::Accepted {
            operation_id,
            item_id,
            replica_revision,
        },
        RuntimeResponse::ItemDraftRefused { field } => BrowserAnswer::ItemDraftRefused { field },
        RuntimeResponse::ItemDraftFits => BrowserAnswer::ItemDraftFits,
        RuntimeResponse::ItemEditNotSaved {
            operation_id,
            rejection_code,
        } => BrowserAnswer::ItemEditNotSaved {
            operation_id,
            rejection_code,
        },
        RuntimeResponse::ActivityRecorded => BrowserAnswer::ActivityRecorded,

        _ => return Err(denied()),
    })
}
