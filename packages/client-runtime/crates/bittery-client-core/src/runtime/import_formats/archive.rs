use super::*;
use std::io::{Cursor, Read};
use zip::ZipArchive;

pub(super) const FILE_BUDGET: u64 = 512 * MIB as u64;

type Tables = BTreeMap<String, Zeroizing<Vec<u8>>>;
pub(super) type Files = BTreeMap<String, ImportFileSource>;

pub(super) fn unpack(bytes: &[u8], limit: usize) -> Parsed<Tables> {
    Ok(read_zip(bytes, limit, false)?.0)
}

pub(super) fn with_files(bytes: &[u8]) -> Parsed<(Tables, Files)> {
    read_zip(bytes, 4096, true)
}

/// Validate each member, including CRC and real expanded size. Keep only the tables in
/// memory. A file is a range in the original ZIP until its Item is ready to receive it.
fn read_zip(bytes: &[u8], limit: usize, with_files: bool) -> Parsed<(Tables, Files)> {
    use Error::ArchiveReadFailed as Bad;
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| Bad)?;
    if zip.len() > limit {
        return Err(Error::ImportLimit.into());
    }
    if zip.has_overlapping_files().map_err(|_| Bad)? {
        return Err(Bad.into());
    }
    let mut tables = Tables::new();
    let mut files = Files::new();
    let mut left = MAX_INPUT as u64;
    let mut file_budget = FILE_BUDGET;
    for i in 0..zip.len() {
        let entry = zip.by_index(i).map_err(|_| Bad)?;
        let name = entry.name().map_err(|_| Bad)?.into_owned();
        if entry.enclosed_name().is_none()
            || name.contains('\\')
            || name.split('/').any(|s| s == "..")
            || entry.is_symlink()
            || entry.encrypted()
        {
            return Err(Bad.into());
        }
        if entry.is_dir() {
            continue;
        }
        let size = entry.size();
        if with_files && (name.starts_with("files/") || name.contains("/files/")) {
            if size > MAX_FILE as u64 || size > file_budget {
                // Leave this member unopened. Both archive readers warn about a
                // missing file on the Item that referenced it.
                continue;
            }
            let offset = entry.data_start().ok_or(Bad)?;
            let length = entry.compressed_size();
            if offset
                .checked_add(length)
                .is_none_or(|end| end > bytes.len() as u64)
            {
                return Err(Bad.into());
            }
            let deflated = match entry.compression() {
                zip::CompressionMethod::Stored if size == length => false,
                zip::CompressionMethod::Deflated => true,
                _ => return Err(Bad.into()),
            };
            let source = ImportFileSource::Archive {
                offset: offset as u32,
                length: length as u32,
                size: size as u32,
                deflated,
            };
            let actual =
                std::io::copy(&mut entry.take(size + 1), &mut std::io::sink()).map_err(|_| Bad)?;
            if actual != size || files.insert(name, source).is_some() {
                return Err(Bad.into());
            }
            file_budget -= size;
        } else {
            if size > left {
                return Err(Error::ImportLimit.into());
            }
            let mut data = Zeroizing::new(Vec::new());
            entry
                .take(size + 1)
                .read_to_end(&mut data)
                .map_err(|_| Bad)?;
            if data.len() as u64 != size || tables.insert(name, data).is_some() {
                return Err(Bad.into());
            }
            left -= size;
        }
    }
    Ok((tables, files))
}

pub(super) fn bittery(bytes: &[u8], out: &mut Preview) -> Parsed<()> {
    let (mut tables, mut files) = with_files(bytes)?;
    let payload = tables
        .remove("export.json")
        .ok_or(Error::MissingExportData)?;
    let root: Value = serde_json::from_slice(&payload).map_err(|_| Error::InvalidExportDataJson)?;
    if list(&root["vaults"]).is_empty() {
        return Err(Error::NoVaultsFound.into());
    }
    for v in list(&root["vaults"]) {
        let id = v["id"].as_str().ok_or(Error::ImportDamaged)?;
        if out.indices.contains_key(id) {
            return Err(Error::ImportDamaged.into());
        }
        out.vault(id, string(&v["name"]), None);
        out.spend(0)?;
    }
    for item in list(&root["items"]) {
        out.spend(0)?;
        let vault = *out
            .indices
            .get(string(&item["vaultId"]))
            .ok_or(Error::ImportDamaged)?;
        let data = &item["data"];
        let category = match string(&item["category"]) {
            "totp" => "authenticator",
            s => s,
        };
        let draft: ItemDraft =
            serde_json::from_value(serde_json::json!({"category":category,"data":data}))
                .map_err(|_| Error::ImportDamaged)?;
        let mut missing = Vec::new();
        for file in list(&item["attachments"]) {
            let path = string(&file["path"]);
            let name = string(&file["filename"]);
            if let Some(data) = files.remove(path).filter(|_| path.starts_with("files/")) {
                let content_type = file["contentType"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("application/octet-stream");
                out.attach(vault, name, content_type, data);
            } else {
                missing.push(name);
            }
        }
        if !missing.is_empty() {
            out.warn(
                Warning::AttachmentsSkipped,
                [("title", draft.title()), ("files", &missing.join(", "))],
            );
        }
        out.add(vault, draft, item["favorite"] == true);
    }
    Ok(())
}
