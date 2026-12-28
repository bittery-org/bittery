//! Which passwords somebody should change, and what matters most.
//!
//! The Web makes the same in `packages/app/src/security/password-report.ts`: whoever changes one of them
//! changes the other one too. All of it is made from what is open and is gone with the next Lock.
use super::item_list::{tags, vaults_in_order, Titles};
use super::logins::is_here;
use super::projections::{locked, vaults_that_are_here, SeenParts};
use super::protects::protects;
use super::session::Access;
use super::shown_items::{ShownItems, ShownVaults};
use super::*;
use crate::{
    found_text::Name,
    password_rating::rate,
    protocol::{
        LeakProgress, PasswordGroup, PasswordProblem, PasswordReportProjection, Protects,
        PublicItemDraft, ReportedPassword,
    },
    FormerMember, LeakCheck, NewPasswordStrength,
};
use std::borrow::Borrow;
use std::cmp::Reverse;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

#[derive(PartialEq, Eq)]
struct Password(Zeroizing<String>);

impl Hash for Password {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.as_str().hash(state);
    }
}

impl Borrow<str> for Password {
    fn borrow(&self) -> &str {
        &self.0
    }
}

/// What a report was made from: the Items, who left, the leaks, and the ratings.
pub(super) struct SeenReport(u64, Arc<Vec<FormerMember>>, Arc<LeakCheck>, u64);

impl SeenReport {
    pub(super) fn of(shown: &ShownItems, ratings: &Ratings) -> Self {
        let (former_members, leaks) = (shown.former_members.clone(), shown.leak_check.clone());
        Self(shown.items_number, former_members, leaks, ratings.number)
    }

    pub(super) fn is(&self, before: &Option<Self>) -> bool {
        before.as_ref().is_some_and(|before| {
            (self.0, self.3) == (before.0, before.3)
                && Arc::ptr_eq(&self.1, &before.1)
                && Arc::ptr_eq(&self.2, &before.2)
        })
    }
}

/// Which passwords are easy to guess. To find out takes about a millisecond, so nobody does it twice.
#[derive(Default)]
pub(super) struct Ratings {
    known: HashMap<Password, bool>,
    /// Another number whenever all passwords have an answer again. In between a report would only change
    /// with every single one.
    number: u64,
}

struct Login<'a> {
    item: &'a ItemProjection,
    password: &'a str,
    protects: Option<Protects>,
    name: Name<'a>,
}

impl Login<'_> {
    /// What matters most first, and otherwise by name.
    fn by_weight(&self, other: &Self) -> std::cmp::Ordering {
        let rank = rank(self.protects).cmp(&rank(other.protects));
        rank.then_with(|| self.name.cmp(&other.name))
    }
}

/// What protects nothing in particular comes last.
fn rank(protects: Option<Protects>) -> (bool, Option<Protects>) {
    (protects.is_none(), protects)
}

fn password(item: &ItemProjection) -> Option<&str> {
    let PublicItemDraft::Login(login) = &item.data else {
        return None;
    };
    login.password.as_deref().filter(|it| !it.is_empty())
}

/// A password is as old as its Item, or as the change that brought it.
fn since(item: &ItemProjection) -> String {
    let changes = match &item.data {
        PublicItemDraft::Login(login) => login.password_history.as_slice(),
        _ => &[],
    };
    let dates = changes.iter().map(|entry| &entry.changed_at);
    let last = dates
        .chain([&item.created_at])
        .filter_map(|date| Some((OffsetDateTime::parse(date, &Rfc3339).ok()?, date)))
        .max_by_key(|(at, _)| *at);
    last.map_or(&item.created_at, |(_, date)| date).clone()
}

fn password_report(
    account_id: &AccountId,
    shown: &ShownItems,
    vaults: &ShownVaults,
    former_members: &[FormerMember],
    ratings: &Ratings,
) -> PasswordReportProjection {
    let present: HashSet<_> = vaults.list.iter().map(|it| it.vault_id.as_str()).collect();
    let here = || {
        let items = shown.items.iter();
        items.filter(|item| is_here(item) && present.contains(item.vault_id.as_str()))
    };
    let titles = Titles::of(here());
    let mut logins: Vec<_> = here()
        .filter_map(|item| {
            Some(Login {
                item,
                password: password(item)?,
                protects: protects(item.data.title(), tags(&item.data)),
                name: Name::of(item.data.title()),
            })
        })
        .collect();
    logins.sort_by(Login::by_weight);

    let mut same: HashMap<&str, Vec<usize>> = HashMap::new();
    for (index, login) in logins.iter().enumerate() {
        same.entry(login.password).or_default().push(index);
    }
    let reported = |login: &Login<'_>| {
        let others = &same[login.password];
        ReportedPassword {
            item: titles.listed(login.item),
            protects: login.protects,
            since: since(login.item),
            length: u32::try_from(login.password.chars().count()).unwrap_or(u32::MAX),
            same_as: (others.len() > 1).then(|| logins[others[0]].item.item_id.clone()),
        }
    };
    let leaked: HashSet<_> = shown.leak_check.leaked.iter().map(String::as_str).collect();
    let is_leaked = |login: &Login<'_>| leaked.contains(login.item.item_id.as_str());
    let is_weak = |login: &Login<'_>| ratings.known.get(login.password).copied();

    let all_leaked: Vec<_> = logins.iter().filter(|it| is_leaked(it)).collect();
    let mut to_change = all_leaked.len();
    let (mut reused, mut weak) = (Vec::new(), Vec::new());
    for (index, login) in logins.iter().enumerate() {
        let others = same[login.password].iter().map(|other| &logins[*other]);
        let others: Vec<_> = others.filter(|it| !is_leaked(it)).collect();
        // The first of them speaks for all.
        let is_first = others
            .first()
            .is_some_and(|first| std::ptr::eq(*first, &logins[index]));
        if !is_first {
            continue;
        }
        let is_guessable = is_weak(login).unwrap_or(false);
        to_change += others.len() - 1 + usize::from(is_guessable);
        if others.len() > 1 {
            reused.push((login, others, is_guessable));
        } else if is_guessable {
            weak.push(login);
        }
    }
    // They stand in the order of their first one already. Of equal ones the bigger group comes first.
    reused.sort_by(|(one, ones, _), (other, others, _)| {
        one.by_weight(other)
            .then_with(|| Reverse(ones.len()).cmp(&Reverse(others.len())))
    });
    let group = |problem, logins: &[&Login<'_>], is_also_weak| PasswordGroup {
        problem,
        passwords: logins.iter().map(|login| reported(login)).collect(),
        is_also_weak,
    };
    let alone = |problem, logins: &[&Login<'_>]| {
        (!logins.is_empty()).then(|| group(problem, logins, false))
    };
    let mut groups: Vec<_> = alone(PasswordProblem::Leaked, &all_leaked)
        .into_iter()
        .collect();
    groups.extend(
        reused
            .iter()
            .map(|(_, logins, is_weak)| group(PasswordProblem::Reused, logins, *is_weak)),
    );
    groups.extend(alone(PasswordProblem::Weak, &weak));

    let in_danger: HashSet<_> = groups
        .iter()
        .flat_map(|group| &group.passwords)
        .map(|it| it.item.item_id.as_str())
        .collect();
    let of_people = former_members.iter().flat_map(|person| &person.passwords);
    let of_people: HashSet<_> = of_people.map(|seen| seen.item_id.as_str()).collect();
    let mut seen: Vec<_> = logins
        .iter()
        .filter(|login| of_people.contains(login.item.item_id.as_str()))
        .collect();
    // Of what protects nothing in particular, the ones in a group come first. Vaults stay together.
    let places = vaults_in_order(&vaults.list).enumerate();
    let places: HashMap<_, _> = places.map(|(at, it)| (it.vault_id.as_str(), at)).collect();
    seen.sort_by_key(|login| {
        let is_calm = login.protects.is_none() && !in_danger.contains(login.item.item_id.as_str());
        let place = places.get(login.item.vault_id.as_str());
        (rank(login.protects), is_calm, place)
    });
    let seen = seen.into_iter().map(reported).collect();
    let count = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
    let check = &shown.leak_check;
    PasswordReportProjection {
        account_id: account_id.clone(),
        is_rated: logins.iter().all(|login| is_weak(login).is_some()),
        total: count(logins.len()),
        to_change: count(to_change),
        groups,
        leaks: LeakProgress {
            is_on: check.is_on,
            unchecked: count(check.unchecked.len()),
            checked_at: check.checked_at.clone(),
        },
        former_members: former_members.to_vec(),
        seen,
    }
}

impl Ratings {
    /// Every password without an answer once. What no Item has any more is forgotten.
    fn follow(&mut self, items: &[ItemProjection]) -> Vec<Zeroizing<String>> {
        let items = items.iter().filter(|item| is_here(item));
        let passwords: HashSet<_> = items.filter_map(password).collect();
        self.known
            .retain(|known, _| passwords.contains(known.borrow() as &str));
        let unknown = passwords
            .into_iter()
            .filter(|it| !self.known.contains_key(*it));
        unknown.map(|it| Zeroizing::new(it.to_owned())).collect()
    }

    fn note(&mut self, password: Zeroizing<String>, is_weak: bool) {
        self.known.insert(Password(password), is_weak);
    }
}

impl Runtime {
    pub(super) fn password_report(
        &self,
        access: &Access,
        account_id: &AccountId,
        seen: &mut SeenParts,
    ) -> Result<RuntimeProjection, RuntimeError> {
        let state = self.require_snapshot(account_id)?;
        let session = access.session(account_id).ok_or_else(locked)?;
        let shown = session.shown();
        let vaults = vaults_that_are_here(&shown, &state);
        // They compare Items of several Vaults, so while one is going there are none.
        let is_behind = !Arc::ptr_eq(&vaults, &shown.vaults);
        let former_members = shown.former_members.as_slice();
        let former_members = if is_behind { &[] } else { former_members };
        seen.take_over(vec![(account_id.clone(), vaults.clone())]);
        let ratings = session.ratings();
        seen.report = Some(SeenReport::of(&shown, &ratings));
        let report = password_report(account_id, &shown, &vaults, former_members, &ratings);
        Ok(RuntimeProjection::PasswordReport(report))
    }

    /// Looks at the passwords of an Account while somebody observes its report, one after the other.
    /// So neither an unlock nor a request waits, and who never asks pays nothing.
    pub(super) async fn rate_passwords(&self) {
        loop {
            let mut wake = std::pin::pin!(self.work.wake.notified());
            wake.as_mut().enable();
            if self.is_closed() {
                return;
            }
            let mut is_done = true;
            for account_id in self.reported_accounts() {
                let Some(session) = self.opened(&account_id) else {
                    continue;
                };
                let unknown = {
                    let shown = session.shown();
                    session.ratings().follow(&shown.items)
                };
                if unknown.is_empty() {
                    continue;
                }
                let alive = session.alive.clone();
                // Nobody holds the keys while the others have their turn.
                drop(session);
                let work = self.rate_all(&account_id, unknown);
                if alive.run(&alive.cancellation(), work).await.is_ok() {
                    self.report_again(&account_id);
                    // There may be other ones meanwhile.
                    is_done = false;
                }
            }
            if is_done {
                wake.await;
            }
        }
    }

    async fn rate_all(
        &self,
        account_id: &AccountId,
        passwords: Vec<Zeroizing<String>>,
    ) -> Result<(), RuntimeError> {
        for password in passwords {
            let is_weak = rate(&password) == NewPasswordStrength::Weak;
            self.session(account_id)?.ratings().note(password, is_weak);
            tokio::task::yield_now().await;
        }
        self.session(account_id)?.ratings().number += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_runtime::{account, login, TestRuntime};
    use super::super::test_server::{Holds, TestServer};
    use super::*;
    use crate::VaultProjection;

    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Case {
        says: String,
        items: Vec<Entry>,
        #[serde(default)]
        weak: Vec<String>,
        #[serde(default)]
        leaked: Vec<String>,
        total: u32,
        to_change: u32,
        groups: Vec<(PasswordProblem, Vec<String>)>,
        #[serde(default)]
        also_weak: Vec<String>,
    }

    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum Entry {
        Plain(String, String),
        Tagged(String, String, Vec<String>),
    }

    #[tokio::test]
    async fn puts_the_same_together_as_the_web() {
        let server = TestServer::new();
        server.add_vault("home", Holds::AsOwner);
        server.add_item("home", "one", &login("One"));
        let device = TestRuntime::start(&server).await;
        let (vaults, pattern) = (device.vaults(), device.item("one").unwrap());

        let cases = include_str!("../../../../../app/src/security/password-report.cases.json");
        let cases: Vec<Case> = serde_json::from_str(cases).unwrap();
        assert!(!cases.is_empty());
        for case in cases {
            check(&case, &pattern, &vaults);
        }
    }

    fn check(case: &Case, pattern: &ItemProjection, vaults: &[VaultProjection]) {
        let (mut shown, mut ratings) = (ShownItems::default(), Ratings::default());
        let mut leaks = LeakCheck::default();
        for (index, entry) in case.items.iter().enumerate() {
            let (title, password, tags) = match entry {
                Entry::Plain(title, password) => (title, password, &[][..]),
                Entry::Tagged(title, password, tags) => (title, password, &tags[..]),
            };
            let mut item = pattern.clone();
            item.item_id = index.to_string();
            let PublicItemDraft::Login(data) = &mut item.data else {
                unreachable!("a Login")
            };
            data.editable.title.clone_from(title);
            data.editable.tags = tags.to_vec();
            data.editable.password = Some(password.clone());
            if case.leaked.contains(password) {
                leaks.leaked.push(item.item_id.clone());
            }
            let is_weak = case.weak.contains(password);
            ratings.note(Zeroizing::new(password.clone()), is_weak);
            shown.items.push(item);
        }
        shown.leak_check = Arc::new(leaks);
        let vaults = ShownVaults {
            list: vaults.to_vec(),
            ..ShownVaults::default()
        };
        let report = password_report(&account(), &shown, &vaults, &[], &ratings);
        let title = |it: &ReportedPassword| it.item.title.clone();
        let names = |group: &PasswordGroup| group.passwords.iter().map(title).collect();
        let groups = report.groups.iter();
        let groups: Vec<_> = groups.map(|it| (it.problem, names(it))).collect();
        let also_weak = report.groups.iter().filter(|group| group.is_also_weak);
        let also_weak: Vec<_> = also_weak.map(|it| title(&it.passwords[0])).collect();
        assert_eq!(
            (report.total, report.to_change),
            (case.total, case.to_change),
            "{}",
            case.says
        );
        assert_eq!(groups, case.groups, "{}", case.says);
        assert_eq!(also_weak, case.also_weak, "{}", case.says);
    }
}
