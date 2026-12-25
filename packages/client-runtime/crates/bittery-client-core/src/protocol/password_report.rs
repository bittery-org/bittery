//! What somebody should do about their passwords. It names Items and reasons, and never a
//! password.
use super::*;

/// What somebody gets into with a password, besides the website itself. What matters most comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum Protects {
    Money,
    Home,
    Server,
    Domain,
    Accounts,
    Code,
    Person,
    Files,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub enum PasswordProblem {
    Leaked,
    Reused,
    Weak,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportedPassword {
    pub item: ListedItem,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protects: Option<Protects>,
    /// A password is as old as its Item, or as the change that brought it.
    pub since: String,
    /// How many characters it has.
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub length: u32,
    /// The first Item with this password, if there are several. It is the same one for all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_as: Option<String>,
}

/// Items that belong together: each is in a data leak or easy to guess, or they have the same password.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PasswordGroup {
    pub problem: PasswordProblem,
    /// What matters most first.
    pub passwords: Vec<ReportedPassword>,
    /// Several Items with one password that is easy to guess as well.
    pub is_also_weak: bool,
}

/// How far the check for data leaks is. What nobody has answered yet is never called safe.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LeakProgress {
    pub is_on: bool,
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub unchecked: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked_at: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PasswordReportProjection {
    #[cfg_attr(feature = "generators", schemars(with = "String"))]
    pub account_id: AccountId,
    /// Bittery has looked at every password. Until then some that are easy to guess may be missing, and
    /// that is so again for a moment after somebody has changed one.
    pub is_rated: bool,
    /// All passwords of Logins.
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub total: u32,
    /// How many really have to be changed: the last one with the same password may keep it.
    #[cfg_attr(feature = "generators", schemars(schema_with = "plain_u32_schema"))]
    pub to_change: u32,
    /// Leaked ones first, then what is used several times, then what is easy to guess. An Item stands in
    /// one group at most.
    pub groups: Vec<PasswordGroup>,
    pub leaks: LeakProgress,
    /// Who lost access and could see passwords that still count. They are not in `to_change`.
    pub former_members: Vec<FormerMember>,
    /// The Items that `former_members` name, what matters most first. They can be in a group as well.
    pub seen: Vec<ReportedPassword>,
}

// Which Items have a bad password is nobody's business, also in a log.
impl fmt::Debug for PasswordReportProjection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PasswordReportProjection([redacted])")
    }
}
