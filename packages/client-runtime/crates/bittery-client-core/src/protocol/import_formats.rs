use super::ImportItemDraft;
use crate::SecretString;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Copy)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ImportFormat {
    #[serde(rename = "1password-1pux")]
    OnePasswordArchive,
    BitteryBttrx,
    Bitwarden,
    Chrome,
    Firefox,
    Keepassxc,
    Keepass1,
    Safari,
    #[serde(rename = "1password-csv")]
    OnePasswordCsv,
    Lastpass,
    Nordpass,
    Dashlane,
    Kdbx,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Copy)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ImportWarningCode {
    UnresolvedReference,
    InvalidItem,
    ArchivedSkipped,
    DeletedSkipped,
    MissingTitle,
    DocumentsSkipped,
    AttachmentsSkipped,
    CategoryFallback,
    TotpSecretMissing,
    TotpKeptInField,
    TotpSettingsUnsupported,
    RepromptNotSupported,
    UnsupportedItemType,
    SshKeysSkipped,
    PasskeysSkipped,
    LinkedFieldSkipped,
    SyncAccountSkipped,
    SeveralCollections,
    StructuredNote,
    DashlaneMissing,
    DashlaneExtra,
    DashlaneExclusions,
    HistorySkipped,
    TrashSkipped,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Copy)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ImportErrorCode {
    UnsupportedFileType,
    ArchiveReadFailed,
    MissingExportData,
    ReadExportDataFailed,
    InvalidExportDataJson,
    NoVaultsFound,
    KeyFileLimit,
    UnlockLimit,
    CsvEmptyFile,
    CsvMalformedQuoting,
    CsvDuplicateHeader,
    CsvMissingHeader,
    CsvRowColumnMismatch,
    CsvUnknownHeaderVariant,
    BitwardenEncryptedExportUnsupported,
    BitwardenAttachmentExportUnsupported,
    KeepassxcKeepass1ExportUnsupported,
    ImportLimit,
    ImportDamaged,
    ImportUnlock,
    ImportUnsupported,
    PasswordRequired,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Copy)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum ImportVaultName {
    NoFolder,
    NoCollection,
    ChromePasswords,
    NoGroup,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportSource {
    pub name: SecretString,
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "super::plain_u32_schema")
    )]
    pub size: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportWarning {
    pub code: ImportWarningCode,
    pub params: BTreeMap<String, SecretString>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportAttachment {
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "super::plain_u32_schema")
    )]
    pub item: u32,
    pub name: SecretString,
    pub content_type: String,
    pub source: ImportFileSource,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ImportFileSource {
    /// The original KDBX is encrypted. Only this in-memory copy holds the file.
    Inline { base64: SecretString },
    /// A checked range in the selected ZIP. The host can slice it without copying.
    Archive {
        #[cfg_attr(
            feature = "generators",
            schemars(schema_with = "super::plain_u32_schema")
        )]
        offset: u32,
        #[cfg_attr(
            feature = "generators",
            schemars(schema_with = "super::plain_u32_schema")
        )]
        length: u32,
        #[cfg_attr(
            feature = "generators",
            schemars(schema_with = "super::plain_u32_schema")
        )]
        size: u32,
        deflated: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportUpload {
    pub is_shared: bool,
    pub claimed_ids: Vec<String>,
    pub retry: bool,
    #[cfg_attr(
        feature = "generators",
        schemars(schema_with = "super::plain_u32_schema")
    )]
    pub size: u32,
    pub deflated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum ImportBatchAction {
    Send,
    Follow,
    Unclear,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImportVault {
    pub id: String,
    pub name: SecretString,
    pub name_code: Option<ImportVaultName>,
    pub items: Vec<ImportItemDraft>,
    pub files: Vec<ImportAttachment>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "generators", derive(schemars::JsonSchema))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum OpenedImport {
    Preview {
        vaults: Vec<ImportVault>,
        warnings: Vec<ImportWarning>,
        is_shared: bool,
        hash: String,
    },
    Failed {
        code: ImportErrorCode,
        params: BTreeMap<String, SecretString>,
    },
}
