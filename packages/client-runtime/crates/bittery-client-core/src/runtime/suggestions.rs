//! What a phone may show above its keyboard. The system keeps it and shows it while Bittery is locked, so it
//! is little: a website, a user name and an ID.
use super::item_list::host_of;
use super::logins::is_here;
use super::session::Session;
use super::*;
use crate::protocol::{LoginSuggestion, PublicItemDraft};
use std::collections::BTreeSet;

pub(super) fn suggestions(session: &Session) -> RuntimeResponse {
    let shown = session.shown();
    let mut suggestions = Vec::new();
    let items = shown.items.iter().filter(|item| is_here(item));
    for item in items.filter(|item| shown.vaults.is_confirmed(&item.vault_id)) {
        let PublicItemDraft::Login(login) = &item.data else {
            continue;
        };
        let item_id = || item.item_id.clone();
        let user_name = || login.username.clone().unwrap_or_default();
        let has_password = login.password.as_ref().is_some_and(|it| !it.is_empty());
        let hosts: BTreeSet<_> = login
            .url
            .iter()
            .chain(&login.urls)
            .filter_map(|address| host_of(address))
            // At home the system could not say which service is open, so nothing is offered beforehand.
            .filter(|host| !crate::websites::leaves_port_open(&format!("https://{host}")))
            // With it in front it is the same address, and the system compares the letters.
            .map(|host| host.strip_prefix("www.").map(str::to_owned).unwrap_or(host))
            .collect();
        for website in hosts {
            if has_password {
                suggestions.push(LoginSuggestion::Password {
                    item_id: item_id(),
                    website: website.clone(),
                    user_name: user_name(),
                });
            }
            if item.has_totp {
                suggestions.push(LoginSuggestion::OneTimeCode {
                    item_id: item_id(),
                    website,
                    user_name: user_name(),
                });
            }
        }
        for passkey in &login.passkeys {
            suggestions.push(LoginSuggestion::Passkey {
                item_id: item_id(),
                rp_id: passkey.rp_id.clone(),
                user_name: passkey.user_name.clone(),
                credential_id: passkey.credential_id.clone(),
                user_handle: passkey.user_handle.clone(),
            });
        }
    }
    RuntimeResponse::LoginSuggestions { suggestions }
}
