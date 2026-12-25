//! The list of Items for a host that shows many of them and opens one. Nothing in it is a secret, and
//! the order and the headings are decided here, so that every native app has the same.
use super::*;

/// Which Items somebody looks at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ItemPlace {
    Everything,
    Favorites,
    Vault { vault_id: String },
    Tag { tag: String },
    Trash,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum ItemSorting {
    ByVault,
    ByUse,
    ByName,
    ByChange,
}

/// What Items have in common that stand below each other.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ItemHeading {
    InVault {
        vault_id: String,
    },
    /// `#` for a name that begins with none.
    Letter {
        letter: String,
    },
    Today,
    Yesterday,
    LastWeek,
    /// Earlier in this month, when `is_now` is set.
    Month {
        #[cfg_attr(feature = "generators", schemars(schema_with = "plain_i32_schema"))]
        year: i32,
        #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
        month: u8,
        is_now: bool,
    },
    NeverUsed,
}

/// What a website or a form asks for, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum ItemStep {
    /// Of a server that no browser opens.
    Address,
    Username,
    Password,
    Code,
    Number,
    Expiry,
    Cvv,
    Note,
    PostalAddress,
}

/// The second line of a row: whose Item it is.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ItemDetail {
    Text {
        value: String,
    },
    /// The last four digits of a card.
    CardEnd {
        value: String,
    },
}

/// The two schemes that most cards belong to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum CardScheme {
    Visa,
    Mastercard,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListedItem {
    pub item_id: String,
    pub vault_id: String,
    pub category: ItemCategory,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<ItemDetail>,
    /// The host of its website.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub website: Option<String>,
    /// The scheme of a card, for its picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<CardScheme>,
    pub favorite: bool,
    pub status: ItemProjectionStatus,
    /// What can be copied from it. The values stay here until somebody asks for one.
    pub steps: Vec<ItemStep>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemSection {
    /// Absent when the list is too short for headings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<ItemHeading>,
    pub items: Vec<ListedItem>,
}

/// Every frame has the whole list. Its rows keep their order while somebody observes it, although they
/// use and change Items meanwhile.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemListProjection {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    /// The one that was asked for, or the one that suits this many Items and Vaults.
    pub sorting: ItemSorting,
    pub sections: Vec<ItemSection>,
    /// How many of the sections, sorted by Vault, have something that was used here.
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub used_sections: u32,
    /// Items here that no key of this Device opens.
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub unreadable: u32,
}

// Names of Items are nobody's business, also in a log.
impl fmt::Debug for ItemListProjection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ItemListProjection([redacted])")
    }
}

impl Drop for ListedItem {
    fn drop(&mut self) {
        self.title.zeroize();
        if let Some(ItemDetail::Text { value } | ItemDetail::CardEnd { value }) = &mut self.detail {
            value.zeroize();
        }
    }
}

/// The place in a note where the words stand. Longer numbers are dots: a list shows no door code.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HitReason {
    pub before: String,
    pub found: String,
    pub after: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemHit {
    pub item: ListedItem,
    /// Why it is one, if not even its name says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<HitReason>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultHit {
    pub vault_id: String,
    /// Somebody has typed its short form.
    pub is_named: bool,
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub item_count: u32,
}

/// The best hits come first everywhere, and among equals what was used last.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemSearchResult {
    /// In the Vault that somebody looks at.
    pub here: Vec<ItemHit>,
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub here_count: u32,
    /// Everywhere else.
    pub elsewhere: Vec<ItemHit>,
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub elsewhere_count: u32,
    pub vaults: Vec<VaultHit>,
    pub tags: Vec<String>,
    /// The Vaults and tags are probably what somebody means, so they stand above the Items.
    pub is_place_meant: bool,
    pub deleted: Vec<ListedItem>,
    /// Names that are a slip of the finger away, if there is nothing else.
    pub near: Vec<ListedItem>,
    /// What shall be bright in the hits: the query without the short form of a Vault.
    pub marked: String,
}

impl fmt::Debug for ItemSearchResult {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ItemSearchResult([redacted])")
    }
}

/// A tag and which of the ten colours it has. The same tag has the same colour on every Device.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TagLook {
    pub name: String,
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub color: u32,
}

/// The ways into the list.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemPlacesProjection {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    /// In the order in which people look for them.
    pub vaults: Vec<VaultProjection>,
    /// The ones that were used here, the last one first.
    pub recent_vault_ids: Vec<String>,
    /// The most used first.
    pub tags: Vec<TagLook>,
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub item_count: u32,
    pub next_vault_color: VaultColor,
    /// Changes that the Server refused, until the person has decided about them. Also those that no list
    /// shows, such as a change in a Vault that is gone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsaved: Vec<UnsavedChange>,
}

impl fmt::Debug for ItemPlacesProjection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ItemPlacesProjection([redacted])")
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpenedItem {
    /// The same as in its row.
    pub listed: ListedItem,
    pub content: ItemProjection,
    /// Other apps on this phone that the person wants this Login for.
    #[cfg(feature = "mobile")]
    #[cfg_attr(feature = "generators", schemars(extend("x-mobile" = true)))]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apps: Vec<AppOfLogin>,
}

/// The one Item that is open. Without an `item` it is gone, or somebody may not see it any more.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpenItemProjection {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<OpenedItem>,
}

impl fmt::Debug for OpenItemProjection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("OpenItemProjection([redacted])")
    }
}
