//! An export is read once, on the Device. Providers produce ordinary Import drafts.
//! The caller decides which Vaults to keep before ImportItems accepts any changes.
use super::{sealed_notes, RequestFile, RuntimeError, RuntimeErrorCode, RuntimeResponse, Session};
use crate::{protocol::*, SecretString};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use zeroize::Zeroizing;
use ImportErrorCode as Error;
use ImportWarningCode as Warning;

mod archive;
mod bitwarden;
use bittery_crypto_core::bitwarden_export as bitwarden_password;
mod csv;
mod dashlane;
mod fields;
mod kdbx;
mod logins;
mod nordpass;
mod one_password;
use fields::*;

pub(super) const PASSKEYS: &str = "import-passkeys";
const MIB: usize = 1024 * 1024;
pub(crate) const MAX_INPUT: usize = 32 * MIB;
pub(crate) const MAX_ARCHIVE: usize = 256 * MIB;
pub(crate) const MAX_KEY_FILE: usize = 64 * 1024;
pub(super) const MAX_FILE: usize = 100 * MIB;
/// About what the smallest warning or Item takes in memory.
const LEAST_SIZE: usize = 512;

fn input_limit(format: ImportFormat) -> usize {
    match format {
        ImportFormat::BitteryBttrx | ImportFormat::OnePasswordArchive => MAX_ARCHIVE,
        _ => MAX_INPUT,
    }
}

type Params = BTreeMap<String, SecretString>;
#[derive(Debug, PartialEq, Eq)]
struct Failure(Error, Params);
type Parsed<T> = Result<T, Failure>;

impl From<Error> for Failure {
    fn from(code: Error) -> Self {
        Self(code, Params::new())
    }
}

fn params<const N: usize>(pairs: [(&str, &str); N]) -> Params {
    pairs
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value.into()))
        .collect()
}

fn limit() -> RuntimeResponse {
    RuntimeResponse::ImportOpened {
        result: OpenedImport::Failed {
            code: Error::ImportLimit,
            params: Params::new(),
        },
    }
}

pub(super) async fn read(
    session: &Session,
    file: &mut Option<RequestFile>,
    format: ImportFormat,
    sources: &[ImportSource],
    password: Option<&str>,
    key_file: Option<&str>,
) -> Result<RuntimeResponse, RuntimeError> {
    let Some(RequestFile::Source(source)) = file else {
        return Err(RuntimeError::new(
            RuntimeErrorCode::SourceFailure,
            "missing import file",
        ));
    };
    let size = sources.iter().map(|s| u64::from(s.size)).sum::<u64>();
    if sources.len() > 64 || size > input_limit(format) as u64 {
        return Ok(limit());
    }
    let mut bytes = Zeroizing::new(Vec::with_capacity(size as usize));
    loop {
        let chunk = source.read(64 * 1024).await?;
        if chunk.is_empty() {
            break;
        }
        if bytes.len() + chunk.len() > size as usize {
            return Ok(limit());
        }
        bytes.extend_from_slice(&chunk);
    }
    let mut result = parse(format, sources, &bytes, password, key_file)
        .unwrap_or_else(|Failure(code, params)| OpenedImport::Failed { code, params });
    if let OpenedImport::Preview { vaults, .. } = &mut result {
        let shown = session.shown();
        let state = shown
            .state
            .as_ref()
            .ok_or_else(|| RuntimeError::invariant("missing import account"))?;
        for vault in vaults {
            for item in &mut vault.items {
                if let ItemDraft::Login(login) = &mut item.draft {
                    if !login.passkeys.is_empty() {
                        item.sealed_passkeys = Some(sealed_notes::seal(
                            state,
                            &session.keys,
                            PASSKEYS,
                            &login.passkeys,
                        )?);
                        zeroize::Zeroize::zeroize(&mut login.passkeys);
                    }
                }
            }
        }
    }
    Ok(RuntimeResponse::ImportOpened { result })
}

fn parse(
    format: ImportFormat,
    sources: &[ImportSource],
    bytes: &[u8],
    password: Option<&str>,
    key_file: Option<&str>,
) -> Parsed<OpenedImport> {
    use ImportFormat::*;
    if sources.is_empty() || sources.len() > 64 || bytes.len() > input_limit(format) {
        return Err(Error::ImportLimit.into());
    }
    let mut remaining = bytes;
    let mut members = Vec::new();
    for source in sources {
        let (data, rest) = remaining
            .split_at_checked(source.size as usize)
            .ok_or(Error::ImportDamaged)?;
        members.push((source.name.as_ref(), data));
        remaining = rest;
    }
    if !remaining.is_empty() || (format != Dashlane && members.len() != 1) {
        return Err(Error::ImportDamaged.into());
    }
    let name = members[0].0.to_ascii_lowercase();
    let mut out = Preview::default();
    let accept = |extensions: &str| {
        if extensions.split(", ").any(|ext| name.ends_with(ext)) {
            Ok(())
        } else {
            Err(Failure(
                Error::UnsupportedFileType,
                params([("format", extensions)]),
            ))
        }
    };
    let csv = || {
        accept(".csv")?;
        text(bytes)
    };
    let result = match format {
        Dashlane => dashlane::read(&members, &mut out),
        // Databases are identified by their signature, including renamed backups.
        Kdbx => kdbx::read(bytes, password, key_file, &mut out),
        OnePasswordArchive => {
            accept(".1pux")?;
            one_password::read(bytes, &mut out)
        }
        BitteryBttrx => {
            accept(".bttrx")?;
            archive::bittery(bytes, &mut out)
        }
        Bitwarden => {
            if name.ends_with(".zip") || bytes.starts_with(b"PK") {
                return Err(Error::BitwardenAttachmentExportUnsupported.into());
            }
            accept(".json, .csv")?;
            if name.ends_with(".csv") {
                bitwarden::csv(text(bytes)?, &mut out)
            } else {
                bitwarden::json(bytes, password, &mut out)
            }
        }
        Nordpass => nordpass::read(csv()?, &mut out),
        Chrome => logins::chrome(csv()?, &mut out),
        Firefox => logins::firefox(csv()?, &mut out),
        Keepassxc => logins::keepassxc(csv()?, &mut out),
        Keepass1 => logins::keepass1(csv()?, &mut out),
        Safari => logins::safari(csv()?, &mut out),
        OnePasswordCsv => logins::one_password(csv()?, &mut out),
        Lastpass => logins::lastpass(csv()?, &mut out),
    };
    // Whatever does not stop on the way has left something out.
    let result = result.and_then(|()| Ok(out.spend(0)?));
    if let Err(failure) = result {
        if !matches!(failure.0, Error::NoVaultsFound | Error::CsvEmptyFile) {
            return Err(failure);
        }
        out = Preview::default();
    }
    out.vaults.retain(|v| !v.items.is_empty());
    let hash = if members.len() == 1 && format != Dashlane {
        hex::encode(Sha256::digest(bytes))
    } else {
        members.sort_unstable_by_key(|m| m.0);
        let mut hash = Sha256::new();
        for (name, data) in members {
            hash.update(Sha256::digest(name));
            hash.update(Sha256::digest(data));
        }
        hex::encode(hash.finalize())
    };
    Ok(OpenedImport::Preview {
        vaults: out.vaults,
        warnings: out.warnings,
        is_shared: out.shared,
        hash,
    })
}

fn text(bytes: &[u8]) -> Parsed<&str> {
    let text = std::str::from_utf8(bytes).map_err(|_| Error::ReadExportDataFailed)?;
    Ok(text.trim_start_matches('\u{feff}'))
}

#[derive(Default)]
struct Preview {
    vaults: Vec<ImportVault>,
    indices: HashMap<String, usize>,
    warnings: Vec<ImportWarning>,
    shared: bool,
    /// What the preview holds more than once, or has made itself. A few bytes in the file can repeat a long name.
    spent: usize,
}

impl Preview {
    /// Every parser counts here before it repeats something, and looks before each Item whether it has to end.
    fn spend(&mut self, size: usize) -> Result<(), Error> {
        self.spent = self.spent.saturating_add(size);
        if self.spent > MAX_INPUT {
            return Err(Error::ImportLimit);
        }
        Ok(())
    }
    /// Without room nothing is kept. The next look at the budget ends the import.
    fn warn<const N: usize>(&mut self, code: Warning, fields: [(&str, &str); N]) {
        let size = fields.iter().map(|(_, value)| value.len()).sum::<usize>();
        if self.spend(LEAST_SIZE + size).is_ok() {
            self.warnings.push(ImportWarning {
                code,
                params: params(fields),
            });
        }
    }
    fn vault(&mut self, id: &str, name: &str, name_code: Option<ImportVaultName>) -> usize {
        if let Some(index) = self.indices.get(id) {
            return *index;
        }
        let has_room = self.spend(LEAST_SIZE + name.len()).is_ok();
        self.vaults.push(ImportVault {
            id: format!("source-{}", self.vaults.len()),
            name: if has_room { name.into() } else { "".into() },
            name_code,
            items: vec![],
            files: vec![],
        });
        self.indices.insert(id.to_owned(), self.vaults.len() - 1);
        self.vaults.len() - 1
    }
    fn folder(&mut self, name: &str) -> usize {
        match name.trim() {
            "" => self.vault("unfiled", "No Folder", Some(ImportVaultName::NoFolder)),
            name => self.vault(&format!("folder-{name}"), name, None),
        }
    }
    fn title(&mut self, vault: usize, index: usize, title: &str) -> String {
        if !title.trim().is_empty() {
            return title.trim().to_owned();
        }
        let title = format!("Imported item {}", index + 1);
        let name = self.vaults[vault].name.clone();
        self.warn(
            Warning::MissingTitle,
            [
                ("title", &title),
                ("vaultName", &name),
                ("itemNumber", &(index + 1).to_string()),
            ],
        );
        title
    }
    fn add(&mut self, vault: usize, draft: ItemDraft, favorite: bool) {
        if self.spend(LEAST_SIZE).is_ok() {
            self.vaults[vault].items.push(ImportItemDraft {
                draft,
                favorite,
                sealed_passkeys: None,
            });
        }
    }
    /// Attach to the next Item in this Vault. A file never belongs to a different batch.
    fn attach(&mut self, vault: usize, name: &str, content_type: &str, source: ImportFileSource) {
        let v = &mut self.vaults[vault];
        v.files.push(ImportAttachment {
            item: v.items.len() as u32,
            name: name.into(),
            content_type: content_type.to_owned(),
            source,
        });
    }
}

#[cfg(test)]
mod tests;
