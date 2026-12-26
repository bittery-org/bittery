//! What stands in the list, in which order, and what never does.
use super::test_runtime::*;
use super::test_server::*;
use super::*;
use crate::protocol::{
    ItemDetail, ItemHeading, ItemListProjection, ItemPlace, ItemSearchResult, ItemSorting,
    ItemStep, ListedItem,
};
use crate::ItemDraft;

const HOME: &str = "vault-home";
const WORK: &str = "vault-work";
const HOUR: u64 = 3_600_000;

/// Keeps the frames of one list as a host would get them.
#[derive(Default)]
struct Frames(Mutex<Vec<ItemListProjection>>);

impl ObservationSink for Frames {
    fn publish(&self, projection: RuntimeProjection) {
        if let RuntimeProjection::ItemList(list) = projection {
            self.0.lock().unwrap().push(list);
        }
    }
    fn retract(&self) {
        self.0.lock().unwrap().clear();
    }
}

impl Frames {
    fn count(&self) -> usize {
        self.0.lock().unwrap().len()
    }
    fn last(&self) -> ItemListProjection {
        self.0.lock().unwrap().last().expect("a frame").clone()
    }
    fn titles(&self) -> Vec<String> {
        let list = self.last();
        let items = list.sections.iter().flat_map(|section| &section.items);
        items.map(|item| item.title.clone()).collect()
    }
    fn headings(&self) -> Vec<Option<ItemHeading>> {
        let list = self.last();
        let headings = list.sections.iter().map(|section| section.heading.clone());
        headings.collect()
    }
}

fn saved(title: &str, user: &str, address: &str) -> ItemDraft {
    let mut draft = login(title);
    if let ItemDraft::Login(login) = &mut draft {
        login.username = Some(user.into()).filter(|user: &String| !user.is_empty());
        login.url = Some(address.into()).filter(|url: &String| !url.is_empty());
        login.password = Some("hidden-password".into());
        login.tags = vec!["Travel".into()];
    }
    draft
}

async fn device(items: &[(&str, &str, ItemDraft)]) -> TestRuntime {
    let server = TestServer::new();
    server.add_vault(HOME, Holds::AsOwner);
    server.add_vault(WORK, Holds::AsMember);
    for (vault_id, item_id, content) in items {
        server.add_item(vault_id, item_id, content);
    }
    TestRuntime::start(&server).await
}

fn open(
    device: &TestRuntime,
    place: ItemPlace,
    sorting: Option<ItemSorting>,
) -> (Arc<Frames>, Arc<ObservationHandle>) {
    let frames = Arc::new(Frames::default());
    let request = ObservationRequest::ItemList {
        account_id: account(),
        place,
        sorting,
        utc_offset_minutes: 60,
    };
    let handle = device.runtime.observe(request, frames.clone()).unwrap();
    (frames, handle)
}

fn used(item_id: &str) -> RuntimeRequest {
    RuntimeRequest::NoteItemUsed {
        account_id: account(),
        item_id: item_id.into(),
    }
}

#[tokio::test]
async fn a_row_says_whose_it_is_and_never_what_is_secret() {
    let device = device(&[
        (HOME, "bank", saved("Bank", "mira", "https://bank.example")),
        (HOME, "blog", saved("Blog", "", "wolkenkiste.example")),
        (
            HOME,
            "shop-1",
            saved("Laden", "mira", "https://eins.example"),
        ),
        (
            WORK,
            "shop-2",
            saved("Laden", "mira", "https://zwei.example"),
        ),
    ])
    .await;
    let (frames, _observation) = open(&device, ItemPlace::Everything, None);
    let list = frames.last();
    assert_eq!(list.sorting, ItemSorting::ByName);
    assert_eq!(frames.titles(), ["Bank", "Blog", "Laden", "Laden"]);
    let items: Vec<_> = list.sections.iter().flat_map(|it| &it.items).collect();
    let details: Vec<_> = items.iter().map(|item| item.detail.clone()).collect();
    let text = |value: &str| {
        Some(ItemDetail::Text {
            value: value.into(),
        })
    };
    // The two shops are only told apart by their websites.
    let expected = [
        "mira",
        "wolkenkiste.example",
        "eins.example",
        "zwei.example",
    ]
    .map(text);
    assert!(details == expected);
    assert_eq!(items[0].steps, [ItemStep::Username, ItemStep::Password]);
    assert!(!serde_json::to_string(&list)
        .unwrap()
        .contains("hidden-password"));
}

#[tokio::test]
async fn a_row_keeps_its_place_until_somebody_comes_back() {
    let device = device(&[(HOME, "bank", login("Bank")), (HOME, "wiki", login("Wiki"))]).await;
    let place = || ItemPlace::Vault {
        vault_id: HOME.into(),
    };
    let (frames, _observation) = open(&device, place(), None);
    assert_eq!(frames.last().sorting, ItemSorting::ByUse);
    device.request(used("wiki")).await.unwrap();
    // A use changes no row, so nothing is sent at all.
    assert_eq!(
        (frames.count(), frames.titles()),
        (1, vec!["Bank".into(), "Wiki".into()])
    );
    device.accept(device.edit("bank", "Zoo")).await;
    assert_eq!(frames.titles(), ["Wiki", "Zoo"]);

    let (later, _observation) = open(&device, place(), None);
    assert_eq!(later.titles(), ["Wiki", "Zoo"]);
    device.sleep(HOUR);
    device.request(used("bank")).await.unwrap();
    let (latest, _observation) = open(&device, place(), None);
    assert_eq!(latest.titles(), ["Zoo", "Wiki"]);
}

#[tokio::test]
async fn headings_appear_when_there_is_enough_below_them() {
    let names = ["Anna", "ägypten", "Atlas", "Berta", "Boot", "Birne"];
    let ids = ["1", "2", "3", "4", "5", "6"];
    let items: Vec<_> = ids.iter().zip(names).collect();
    let few: Vec<_> = items[..4]
        .iter()
        .map(|(id, name)| (HOME, **id, login(name)))
        .collect();
    let (frames, _observation) = open(&device(&few).await, ItemPlace::Everything, None);
    assert_eq!(frames.headings(), [None]);

    let all: Vec<_> = items
        .iter()
        .map(|(id, name)| (HOME, **id, login(name)))
        .collect();
    let device = device(&all).await;
    let (frames, _observation) = open(&device, ItemPlace::Everything, None);
    let letter = |letter: &str| {
        Some(ItemHeading::Letter {
            letter: letter.into(),
        })
    };
    assert_eq!(frames.headings(), [letter("A"), letter("B")]);
    assert_eq!(
        frames.titles(),
        ["ägypten", "Anna", "Atlas", "Berta", "Birne", "Boot"]
    );

    let (frames, _observation) = open(&device, ItemPlace::Everything, Some(ItemSorting::ByVault));
    let in_vault = |vault_id: &str| {
        Some(ItemHeading::InVault {
            vault_id: vault_id.into(),
        })
    };
    assert_eq!(frames.headings(), [in_vault(HOME)]);
}

#[tokio::test]
async fn the_vault_with_something_used_comes_first() {
    let device = device(&[(HOME, "bank", login("Bank")), (WORK, "wiki", login("Wiki"))]).await;
    device.request(used("wiki")).await.unwrap();
    let (frames, _observation) = open(&device, ItemPlace::Everything, Some(ItemSorting::ByVault));
    assert_eq!(frames.titles(), ["Wiki", "Bank"]);
    assert_eq!(frames.last().used_sections, 1);
}

#[tokio::test]
async fn each_place_has_only_what_belongs_there() {
    let device = device(&[
        (HOME, "bank", saved("Bank", "mira", "")),
        (HOME, "wiki", login("Wiki")),
        (WORK, "mail", login("Mail")),
    ])
    .await;
    device.accept(favorite("mail")).await;
    device.accept(trash("wiki")).await;
    let titles = |place| open(&device, place, None).0.titles();
    assert_eq!(titles(ItemPlace::Everything), ["Bank", "Mail"]);
    assert_eq!(titles(ItemPlace::Favorites), ["Mail"]);
    assert_eq!(
        titles(ItemPlace::Tag {
            tag: "Travel".into()
        }),
        ["Bank"]
    );
    assert_eq!(titles(ItemPlace::Trash), ["Wiki"]);
}

#[tokio::test]
async fn a_lock_takes_the_list_back_and_an_unlock_brings_it_again() {
    let device = device(&[(HOME, "bank", login("Bank"))]).await;
    let (frames, _observation) = open(&device, ItemPlace::Everything, None);
    device.lock().await;
    assert_eq!(frames.count(), 0);
    device.unlock().await;
    assert_eq!(frames.titles(), ["Bank"]);
}

async fn search(device: &TestRuntime, query: &str, vault_id: Option<&str>) -> ItemSearchResult {
    let request = RuntimeRequest::SearchItems {
        account_id: account(),
        query: query.into(),
        vault_id: vault_id.map(Into::into),
    };
    match device.request(request).await {
        Ok(RuntimeResponse::ItemsFound { found }) => found,
        other => panic!("expected hits, got {other:?}"),
    }
}

fn names<'a>(items: impl IntoIterator<Item = &'a ListedItem>) -> Vec<&'a str> {
    let items = items.into_iter();
    items.map(|item| item.title.as_str()).collect()
}

fn hits(found: &ItemSearchResult) -> Vec<&str> {
    names(found.elsewhere.iter().map(|hit| &hit.item))
}

fn with_note(title: &str, note: &str) -> ItemDraft {
    let mut draft = saved(title, "mira", "");
    if let ItemDraft::Login(login) = &mut draft {
        login.notes = Some(note.into());
    }
    draft
}

#[tokio::test]
async fn the_best_hit_comes_first_and_words_stand_in_any_order() {
    let device = device(&[
        (HOME, "1", login("Meine Bank")),
        (HOME, "2", login("Bank")),
        (WORK, "3", saved("Depot", "bankkunde", "")),
        (HOME, "4", login("WordPress, Müller GmbH")),
    ])
    .await;
    assert_eq!(
        hits(&search(&device, "bank", None).await),
        ["Bank", "Meine Bank", "Depot"]
    );
    let found = search(&device, "mueller word", None).await;
    assert_eq!(hits(&found), ["WordPress, Müller GmbH"]);

    let found = search(&device, "bank", Some(WORK)).await;
    assert_eq!(names(found.here.iter().map(|hit| &hit.item)), ["Depot"]);
    assert_eq!((found.here_count, found.elsewhere_count), (1, 2));
    assert_eq!(
        names(&search(&device, "bamk", None).await.near),
        ["Bank", "Meine Bank"]
    );
}

#[tokio::test]
async fn a_word_in_a_note_is_found_without_showing_a_door_code_or_a_password() {
    let note = "Der Schluessel liegt beim Nachbarn, Code 483920 am Tor";
    let device = device(&[(HOME, "1", with_note("Haus", note))]).await;
    let found = search(&device, "nachbar", None).await;
    let reason = found.elsewhere[0].reason.clone().unwrap();
    assert_eq!(reason.before, "… liegt beim ");
    assert_eq!(reason.found, "Nachbar");
    assert_eq!(reason.after, "n, Code •••• am Tor");
    assert!(search(&device, "hidden", None).await.elsewhere.is_empty());
}

#[tokio::test]
async fn the_name_of_a_vault_and_a_tag_lead_there() {
    let device = device(&[(HOME, "1", saved("Bahn", "mira", ""))]).await;
    let found = search(&device, "vault-w", None).await;
    assert_eq!(found.vaults.len(), 1);
    assert_eq!(
        (
            found.vaults[0].vault_id.as_str(),
            found.vaults[0].item_count
        ),
        (WORK, 0)
    );
    assert_eq!(search(&device, "trav", None).await.tags, ["Travel"]);
}

#[tokio::test]
async fn one_value_can_be_copied_while_the_account_is_open() {
    let device = device(&[(HOME, "bank", saved("Bank", "mira", ""))]).await;
    let read = |step| RuntimeRequest::ReadItemValue {
        account_id: account(),
        item_id: "bank".into(),
        step,
    };
    match device.request(read(ItemStep::Password)).await {
        Ok(RuntimeResponse::ItemValueRead { value }) => {
            assert_eq!(&*value, "hidden-password");
        }
        other => panic!("expected the password, got {other:?}"),
    }
    assert!(device.request(read(ItemStep::Cvv)).await.is_err());
    device.lock().await;
    assert!(device.request(read(ItemStep::Password)).await.is_err());
}

#[tokio::test]
async fn items_with_the_same_name_are_counted_where_they_would_be_mixed_up() {
    let device = device(&[
        (HOME, "one", login("GitHub")),
        (HOME, "two", login(" github ")),
        (HOME, "other", login("GitLab")),
        (HOME, "gone", login("GitHub")),
        (WORK, "work", login("GitHub")),
    ])
    .await;
    device.accept(trash("gone")).await;
    let count = async |vault_id: &str, category: crate::ItemCategory, title: &str| {
        let request = RuntimeRequest::CountTwins {
            account_id: account(),
            vault_id: vault_id.into(),
            category,
            title: title.into(),
        };
        match device.request(request).await {
            Ok(RuntimeResponse::TwinsCounted { count }) => count,
            other => panic!("expected a number, got {other:?}"),
        }
    };
    use crate::ItemCategory::{Login, SecureNote};
    assert_eq!(count(HOME, Login, "GITHUB").await, 2);
    assert_eq!(count(WORK, Login, "GitHub").await, 1);
    assert_eq!(count(HOME, SecureNote, "GitHub").await, 0);
    assert_eq!(count(HOME, Login, " ").await, 0);
}

/// Keeps the last way into the lists.
#[derive(Default)]
struct Ways(Mutex<Option<crate::protocol::ItemPlacesProjection>>);

impl ObservationSink for Ways {
    fn publish(&self, projection: RuntimeProjection) {
        if let RuntimeProjection::ItemPlaces(places) = projection {
            *self.0.lock().unwrap() = Some(places);
        }
    }
    fn retract(&self) {
        *self.0.lock().unwrap() = None;
    }
}

#[tokio::test]
async fn the_places_name_what_was_not_saved_until_somebody_decides() {
    let device = device(&[(HOME, "bank", login("Bank"))]).await;
    let ways = Arc::new(Ways::default());
    let request = ObservationRequest::ItemPlaces {
        account_id: account(),
    };
    let _observation = device.runtime.observe(request, ways.clone()).unwrap();
    let unsaved = || {
        let ways = ways.0.lock().unwrap();
        ways.as_ref().expect("a frame").unsaved.clone()
    };
    assert!(unsaved().is_empty());
    let late = device.edit("bank", "Mine");
    device.server.edit_item("bank", &login("Theirs"));
    device.settle().await;
    device.request(late).await.unwrap();
    let [change] = &unsaved()[..] else {
        panic!("expected one change");
    };
    assert!(change.is_question);
    let (frames, _list) = open(&device, ItemPlace::Everything, None);
    let status = || frames.last().sections[0].items[0].status;
    assert_eq!(status(), ItemProjectionStatus::Failed);
    assert_eq!(change.items[0].title.as_deref(), Some("Mine"));
    let request = RuntimeRequest::DismissUnsavedChange {
        account_id: account(),
        operation_id: change.operation_id.clone(),
    };
    device.request(request).await.unwrap();
    assert!(unsaved().is_empty());
    assert_eq!(status(), ItemProjectionStatus::Authoritative);
}

#[derive(Default)]
struct Places(Mutex<Option<crate::protocol::ItemPlacesProjection>>);

impl ObservationSink for Places {
    fn publish(&self, projection: RuntimeProjection) {
        if let RuntimeProjection::ItemPlaces(places) = projection {
            *self.0.lock().unwrap() = Some(places);
        }
    }
    fn retract(&self) {}
}

/// The Web arranges and searches by itself, because it holds every Item anyway. It reads the same list, so
/// that a phone and the Web show the same.
#[tokio::test]
async fn a_list_and_a_search_are_the_same_as_on_the_web() {
    let cases = include_str!("../../../../item-list-cases.json");
    let cases: serde_json::Value = serde_json::from_str(cases).unwrap();
    let text = |value: &serde_json::Value| value.as_str().unwrap().to_owned();
    let at = |value: &serde_json::Value| {
        let format = &time::format_description::well_known::Rfc3339;
        let moment = time::OffsetDateTime::parse(&text(value), format).unwrap();
        u64::try_from(moment.unix_timestamp()).unwrap() * 1_000
    };
    let server = TestServer::new();
    for vault in cases["vaults"].as_array().unwrap() {
        let is_shared = vault["vaultType"] == "team";
        let holds = if is_shared {
            Holds::AsMember
        } else {
            Holds::AsOwner
        };
        server.add_vault(&text(&vault["vaultId"]), holds);
        server.change(|state| {
            let added = state.vaults.last_mut().unwrap();
            added.name = text(&vault["name"]);
            added.icon = vault["icon"].as_str().map(str::to_owned);
            added.short_form = vault["shortForm"].clone();
        });
    }
    let items = cases["items"].as_array().unwrap();
    for item in items {
        let draft = serde_json::json!({ "category": item["category"], "data": item["data"] });
        let draft = serde_json::from_value(draft).unwrap();
        server.add_item(&text(&item["vaultId"]), &text(&item["itemId"]), &draft);
        server.change(|state| {
            let added = state.items.last_mut().unwrap();
            added.updated_at = text(&item["updatedAt"]);
            added.deleted_at = item["deletedAt"].as_str().map(str::to_owned);
        });
    }
    let device = TestRuntime::start(&server).await;
    let wait_until = |moment: u64| device.sleep(moment - device.runtime.clock.now_ms().unwrap());
    let is_used = items.iter().filter(|item| item["usedAt"].is_string());
    let mut uses: Vec<_> = is_used
        .map(|item| (at(&item["usedAt"]), text(&item["itemId"])))
        .collect();
    uses.sort();
    for (moment, item_id) in uses {
        wait_until(moment);
        device.request(used(&item_id)).await.unwrap();
    }
    wait_until(at(&cases["now"]));

    let id = |item: &ListedItem| item.item_id.clone();
    let heading = |heading: &Option<ItemHeading>| match heading {
        None => String::new(),
        Some(ItemHeading::InVault { vault_id }) => vault_id.clone(),
        Some(ItemHeading::Letter { letter }) => letter.clone(),
        Some(ItemHeading::Today) => "Today".into(),
        Some(ItemHeading::Yesterday) => "Yesterday".into(),
        Some(ItemHeading::LastWeek) => "In the last 7 days".into(),
        Some(ItemHeading::NeverUsed) => "Never used here".into(),
        Some(ItemHeading::Month {
            year,
            month,
            is_now,
        }) => {
            let name = time::Month::try_from(*month).unwrap();
            match (is_now, year) {
                (true, _) => format!("Earlier in {name}"),
                (false, 2026) => name.to_string(),
                (false, _) => format!("{name} {year}"),
            }
        }
    };
    let expected = &cases["expected"];
    let (everything, _observation) = open(&device, ItemPlace::Everything, None);
    let everything = everything.last();
    let rows = everything.sections.iter().flat_map(|it| &it.items);
    let details: serde_json::Map<String, serde_json::Value> = rows
        .map(|row| {
            let detail = match &row.detail {
                None => String::new(),
                Some(ItemDetail::Text { value }) => value.clone(),
                Some(ItemDetail::CardEnd { value }) => format!("ends in {value}"),
                Some(ItemDetail::SecureNote) => "Secure note".into(),
            };
            (id(row), detail.into())
        })
        .collect();
    assert_eq!(serde_json::Value::from(details), expected["details"]);
    let places = Arc::new(Places::default());
    let request = ObservationRequest::ItemPlaces {
        account_id: account(),
    };
    let _places = device.runtime.observe(request, places.clone()).unwrap();
    let places = places.0.lock().unwrap().clone().unwrap();
    let vaults: Vec<_> = places.vaults.iter().map(|it| &it.vault_id).collect();
    assert_eq!(serde_json::json!(vaults), expected["vaults"]);
    let tags: Vec<_> = places.tags.iter().map(|it| &it.name).collect();
    assert_eq!(serde_json::json!(tags), expected["tags"]);
    let lists = expected["lists"].as_array().unwrap().iter().map(|wanted| {
        let place = match wanted["vaultId"].as_str() {
            None => ItemPlace::Everything,
            Some(vault_id) => ItemPlace::Vault {
                vault_id: vault_id.into(),
            },
        };
        let sorting = match wanted["sorting"].as_str().unwrap() {
            "name" => ItemSorting::ByName,
            "used" => ItemSorting::ByUse,
            "changed" => ItemSorting::ByChange,
            _ => ItemSorting::ByVault,
        };
        let request = ObservationRequest::ItemList {
            account_id: account(),
            place,
            sorting: Some(sorting),
            utc_offset_minutes: 0,
        };
        let frames = Arc::new(Frames::default());
        let _observation = device.runtime.observe(request, frames.clone()).unwrap();
        let list = frames.last();
        let sections = list.sections.iter();
        let sections = sections.map(|it| {
            let items = it.items.iter().map(id).collect::<Vec<_>>();
            serde_json::json!([heading(&it.heading), items])
        });
        let mut found = wanted.clone();
        found["sections"] = sections.collect();
        if wanted["usedVaults"].is_number() || list.used_sections > 0 {
            found["usedVaults"] = list.used_sections.into();
        }
        found
    });
    let lists: serde_json::Value = lists.collect();
    let mut searches = Vec::new();
    for wanted in expected["searches"].as_array().unwrap() {
        let query = wanted["query"].as_str().unwrap();
        let found = search(&device, query, None).await;
        let hits = found.elsewhere.iter().map(|hit| id(&hit.item));
        let mut answer = serde_json::json!({ "query": query, "hits": hits.collect::<Vec<_>>() });
        let first = found.elsewhere.first();
        if let Some(reason) = first.and_then(|hit| hit.reason.as_ref()) {
            answer["reason"] = serde_json::to_value(reason).unwrap();
        }
        let vaults = found.vaults.iter().map(|hit| hit.vault_id.clone());
        for (name, found) in [
            ("vaults", vaults.collect()),
            ("tags", found.tags.clone()),
            ("deleted", found.deleted.iter().map(id).collect()),
            ("near", found.near.iter().map(id).collect::<Vec<_>>()),
        ] {
            if !found.is_empty() {
                answer[name] = found.into();
            }
        }
        if found.is_place_meant {
            answer["isPlaceMeant"] = true.into();
        }
        searches.push(answer);
    }
    assert_eq!(lists, expected["lists"]);
    let wanted = expected["searches"].as_array().unwrap();
    let differ: Vec<_> = searches
        .iter()
        .zip(wanted)
        .filter(|it| it.0 != it.1)
        .collect();
    assert!(differ.is_empty(), "(found, wanted): {differ:#?}");
}
