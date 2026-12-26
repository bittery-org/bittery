//! Which Logins another app on the phone gets. One belongs to it if the website of the Login names the
//! app, or if the person said so once on this Device. Everything else needs a choice each time.
use super::app_links::with_fingerprints;
use super::logins::{in_order, is_here, not_here, values_of, Found, OpenLogin};
use super::*;
use crate::{
    protocol::{LoginForPage, LoginsForPage, PhoneApp, PublicItemDraft, WhatToSave},
    websites::hosts_of_app,
};
use std::{collections::HashSet, future::Future as _, task::Poll};

/// Android waits five seconds for an answer.
const PATIENCE_MS: u64 = 4_000;
/// Each is one more request, and almost always there is one website.
const MOST_HOSTS: usize = 6;

/// An app and the hosts that say it is theirs.
struct KnownApp {
    app: PhoneApp,
    hosts: HashSet<String>,
}

impl KnownApp {
    fn login(&self, login: &OpenLogin<'_>) -> Option<LoginForPage> {
        let package_name = &self.app.package_name;
        let is_named = |address: &&String| {
            let hosts = hosts_of_app(address, package_name);
            hosts.iter().any(|host| self.hosts.contains(host))
        };
        let is_remembered = login.apps.is_some_and(|apps| apps.have(&self.app));
        let address = login.addresses().find(is_named);
        let address = address.or_else(|| login.addresses().next().filter(|_| is_remembered));
        (is_remembered || address.is_some())
            .then(|| login.shown_as(address.map_or("", String::as_str), true, false))
    }
}

impl Runtime {
    /// Asks only websites whose name is in the package. The request says nothing about the person.
    async fn hosts_that_name(
        &self,
        app: &PhoneApp,
        mut hosts: Vec<String>,
        cancellation: &RequestCancellation,
    ) -> HashSet<String> {
        let mut seen = HashSet::new();
        hosts.retain(|host| seen.insert(host.clone()));
        hosts.truncate(MOST_HOSTS);
        let mut naming = HashSet::new();
        let mut asked: Vec<_> = hosts
            .iter()
            .map(|host| {
                Box::pin(async move { (host, self.is_app_of(host, app, cancellation).await) })
            })
            .collect();
        // All at once, so that one without an answer does not hold up the others.
        let ask = std::future::poll_fn(|context| {
            asked.retain_mut(|ask| match ask.as_mut().poll(context) {
                Poll::Ready((host, is_named)) => {
                    naming.extend(is_named.then(|| host.clone()));
                    false
                }
                Poll::Pending => true,
            });
            match asked.is_empty() {
                true => Poll::Ready(()),
                false => Poll::Pending,
            }
        });
        crate::device_timer::within(&*self.device_timer, PATIENCE_MS, ask).await;
        naming
    }

    async fn know(
        &self,
        app: PhoneApp,
        cancellation: &RequestCancellation,
    ) -> Result<KnownApp, RuntimeError> {
        let app = with_fingerprints(app).ok_or_else(not_here)?;
        let mut hosts = Vec::new();
        self.each_login(|login| {
            let addresses = login.addresses();
            hosts.extend(addresses.flat_map(|it| hosts_of_app(it, &app.package_name)));
        })?;
        let hosts = self.hosts_that_name(&app, hosts, cancellation).await;
        Ok(KnownApp { app, hosts })
    }

    pub(super) async fn find_logins_for_app(
        &self,
        app: PhoneApp,
        cancellation: &RequestCancellation,
    ) -> Answer {
        let known = match self.know(app, cancellation).await {
            Ok(known) => known,
            Err(error) => return Answer::from(Err(error)),
        };
        let mut found = Vec::new();
        let looked = self.each_login(|login| {
            found.extend(known.login(&login).map(|shown| Found {
                login: shown,
                used: login.used,
            }));
        });
        let logins = LoginsForPage {
            logins: in_order(found),
            similar: None,
            is_port_open: false,
            same_host: Vec::new(),
        };
        match looked {
            Ok(belongs_to) => Answer {
                outcome: Ok(RuntimeResponse::LoginsFound { logins }),
                belongs_to,
            },
            Err(error) => Answer::from(Err(error)),
        }
    }

    pub(super) async fn find_what_to_save_for_app(
        &self,
        app: PhoneApp,
        user_name: &str,
        password: &str,
        preferred: Option<&AccountId>,
        cancellation: &RequestCancellation,
    ) -> Answer {
        let what = |answer| Answer::from(Ok(RuntimeResponse::WhatToSave { answer }));
        if password.is_empty() {
            return what(WhatToSave::Nothing);
        }
        if self.unlocked_accounts().is_empty() {
            return what(WhatToSave::Locked);
        }
        match self.know(app, cancellation).await {
            Ok(known) => self.what_is_new(user_name, password, None, preferred, |login| {
                known.login(login)
            }),
            Err(error) => Answer::from(Err(error)),
        }
    }

    /// As `fill_in`. `is_foreign` says that the person has seen the app and wants it all the same.
    pub(super) async fn fill_in_app(
        &self,
        session: &Session,
        request: RuntimeRequest,
        cancellation: RequestCancellation,
    ) -> Result<RuntimeResponse, RuntimeError> {
        let RuntimeRequest::FillInApp {
            account_id,
            item_id,
            app,
            wanted,
            is_foreign,
        } = request
        else {
            unreachable!("only this request fills in an app")
        };
        let app = with_fingerprints(app).ok_or_else(not_here)?;
        let to_ask = {
            let shown = session.shown();
            let item = shown.items.iter().find(|it| it.item_id == item_id);
            match item.filter(|item| is_here(item)).map(|item| &item.data) {
                Some(PublicItemDraft::Login(login)) => {
                    let apps = shown.notes.apps_of(&item_id);
                    let is_known = is_foreign || apps.is_some_and(|apps| apps.have(&app));
                    let addresses = login.url.iter().chain(&login.urls);
                    let hosts = addresses.flat_map(|it| hosts_of_app(it, &app.package_name));
                    (!is_known).then(|| hosts.collect::<Vec<_>>())
                }
                // They belong to no website and no app, so a person has always chosen them.
                Some(PublicItemDraft::CreditCard(_) | PublicItemDraft::Identity(_)) => None,
                _ => return Err(not_here()),
            }
        };
        if let Some(hosts) = to_ask {
            let naming = self.hosts_that_name(&app, hosts, &cancellation).await;
            if naming.is_empty() {
                return Err(not_here());
            }
        }
        let values = {
            let shown = session.shown();
            let item = shown.items.iter().find(|it| it.item_id == item_id);
            let item = item.filter(|item| is_here(item)).ok_or_else(not_here)?;
            values_of(&shown, session, item, &wanted, self.clock.now_ms()?)
        };
        let _ = self.note_item_used(account_id, &item_id).await;
        // The next page of an app asks for itself.
        let has_more = false;
        Ok(RuntimeResponse::FilledIn { values, has_more })
    }
}
