use super::*;
use neotales_keepass::{
    Entry, Group, KdbxCredentials, KdbxError, KdbxFailureKind, KdbxFile, KdbxKeyFile,
    KdbxReadLimits, KeePassDatabase,
};
use Error::{
    ImportDamaged as Damaged, ImportLimit as Limit, ImportUnlock as UnlockFailed,
    ImportUnsupported as Unsupported,
};

fn failure(error: KdbxError) -> Error {
    match error.kind {
        KdbxFailureKind::ResourceLimit => Error::UnlockLimit,
        KdbxFailureKind::Authentication | KdbxFailureKind::InvalidArgument => UnlockFailed,
        KdbxFailureKind::Unsupported => Unsupported,
        _ => Damaged,
    }
}

pub(super) fn read(
    bytes: &[u8],
    password: Option<&str>,
    key_file: Option<&str>,
    out: &mut Preview,
) -> Parsed<()> {
    if !bytes.starts_with(&[3, 217, 162, 154, 103, 251, 75, 181]) {
        return Err(Failure(
            Error::UnsupportedFileType,
            params([("format", ".kdbx")]),
        ));
    }
    if bytes.len() < 128 {
        return Err(Damaged.into());
    }
    open(
        bytes,
        password.ok_or(Error::PasswordRequired)?,
        key_file,
        out,
    )?;
    Ok(())
}

fn open(
    bytes: &[u8],
    password: &str,
    key_file: Option<&str>,
    out: &mut Preview,
) -> Result<(), Error> {
    let mut credentials = if let Some(encoded) = key_file {
        if encoded.len() > MAX_KEY_FILE.div_ceil(3) * 4 {
            return Err(Error::KeyFileLimit);
        }
        let key = Zeroizing::new(BASE64.decode(encoded).map_err(|_| UnlockFailed)?);
        if key.len() > MAX_KEY_FILE {
            return Err(Error::KeyFileLimit);
        }
        let provider = KdbxKeyFile::parse(&key).map_err(|error| match error.kind {
            KdbxFailureKind::ResourceLimit => Error::KeyFileLimit,
            _ => UnlockFailed,
        })?;
        KdbxCredentials::with_provider(
            (!password.is_empty()).then_some(password),
            Box::new(provider),
        )
    } else {
        KdbxCredentials::password(password)
    }
    .map_err(failure)?;
    let limits = KdbxReadLimits {
        max_input_bytes: MAX_INPUT as u64,
        max_decompressed_bytes: MAX_INPUT as u64,
        max_binary_bytes: MAX_INPUT as u64,
        // Native builds use hardware AES. In the shared browser worker,
        // a 100M-round database otherwise blocks every request for minutes.
        max_aes_kdf_rounds: if cfg!(target_arch = "wasm32") {
            20_000_000
        } else {
            100_000_000
        },
        max_argon2_memory_kib: 256 * 1024,
        max_argon2_time: 64,
        max_argon2_lanes: 16,
        max_argon2_work_kib_passes: 2048 * 1024,
        max_xml_depth: 64,
        allow_kdbx3: true,
        ..KdbxReadLimits::default()
    };
    let db = KdbxFile::load(bytes, &mut credentials, &limits).map_err(failure)?;
    let mut found = Found::default();
    found.index(&db, &db.root);
    found.walk(&db, &db.root, "", false, out)?;
    for (count, code) in [
        (found.trash, Warning::TrashSkipped),
        (found.history, Warning::HistorySkipped),
    ] {
        if count > 0 {
            out.warn(code, [("count", &count.to_string())]);
        }
    }
    Ok(())
}

#[derive(Default)]
struct Found<'a> {
    entries: HashMap<[u8; 16], &'a Entry>,
    count: usize,
    trash: usize,
    history: usize,
    expanded: usize,
}

fn has_reference(text: &str) -> bool {
    text.as_bytes()
        .windows(5)
        .any(|p| p.eq_ignore_ascii_case(b"{REF:"))
}

impl<'a> Found<'a> {
    fn index(&mut self, db: &KeePassDatabase, group: &'a Group) {
        if group.id == db.meta.recycle_bin_uuid {
            return;
        }
        for entry in &group.entries {
            self.entries.insert(*entry.id.as_bytes(), entry);
        }
        for child in &group.groups {
            self.index(db, child);
        }
    }

    /// Resolve whole-field UUID references without moving protected values into
    /// visible fields. Leave ambiguous searches and cycles for the user to check.
    fn resolve(
        &mut self,
        mut value: String,
        key: &str,
        code: char,
    ) -> Result<Option<String>, Error> {
        for _ in 0..16 {
            if !has_reference(&value) {
                self.expanded += value.len();
                if self.expanded > MAX_INPUT {
                    return Err(Limit);
                }
                return Ok(Some(value));
            }
            if value.len() != 42 {
                return Ok(None);
            }
            let upper = value.to_ascii_uppercase();
            let Some(id) = upper
                .strip_prefix(&format!("{{REF:{code}@I:"))
                .and_then(|s| s.strip_suffix('}'))
            else {
                return Ok(None);
            };
            let mut uuid = [0u8; 16];
            if hex::decode_to_slice(id, &mut uuid).is_err() {
                return Ok(None);
            }
            let Some(entry) = self.entries.get(&uuid) else {
                return Ok(None);
            };
            let Some(field) = entry.field(key) else {
                return Ok(None);
            };
            if code != 'P' && (field.protected || field.protect_in_memory) {
                return Ok(None);
            }
            value = field.value.reveal_text().map_err(failure)?.to_string();
        }
        Ok(None)
    }

    fn walk(
        &mut self,
        db: &KeePassDatabase,
        group: &Group,
        path: &str,
        trash: bool,
        out: &mut Preview,
    ) -> Result<(), Error> {
        let trash = trash || group.id == db.meta.recycle_bin_uuid;
        for entry in &group.entries {
            if trash {
                self.trash += 1;
                continue;
            }
            self.history += entry.history.len();
            // The same group path and pooled binary can occur on many Items.
            self.expanded += path.len();
            if self.expanded > MAX_INPUT {
                return Err(Limit);
            }
            let vault = if path.is_empty() {
                out.vault("root", "No Group", Some(ImportVaultName::NoGroup))
            } else {
                out.folder(path)
            };
            let i = self.count;
            self.count += 1;
            let mut fields = BTreeMap::new();
            for f in entry.fields() {
                fields.insert(
                    f.key(),
                    (
                        f.value.reveal_text().map_err(failure)?,
                        f.protected || f.protect_in_memory,
                    ),
                );
            }
            let mut take = |key: &str| {
                fields
                    .remove(key)
                    .map(|(value, _)| value.to_string())
                    .unwrap_or_default()
            };
            let id = format!("kdbx-{i}");
            let mut preserved = Vec::new();
            let mut resolve = |key, code| -> Result<String, Error> {
                let raw = take(key);
                if let Some(value) = self.resolve(raw.clone(), key, code)? {
                    return Ok(value);
                }
                field(&mut preserved, &id, key, &raw, CustomFieldKind::Password);
                Ok(String::new())
            };
            let raw_title = resolve("Title", 'T')?;
            let mut data = login(
                raw_title.trim().into(),
                &resolve("URL", 'A')?,
                &resolve("UserName", 'U')?,
                &resolve("Password", 'P')?,
                &resolve("Notes", 'N')?,
            );
            let mut unresolved = !preserved.is_empty();
            data.custom_fields = preserved;
            data.tags = entry.tags.clone();
            let mut otp = take("otp");
            if otp.is_empty() {
                let mut seed = take("TimeOtp-Secret-Base32");
                if seed.is_empty() {
                    seed = take("TOTP Seed");
                }
                if !seed.is_empty() {
                    let settings = take("TOTP Settings");
                    let (step, digits) = settings.split_once(';').unwrap_or_default();
                    let mut query = url::form_urlencoded::Serializer::new(String::new());
                    query.append_pair("secret", &seed);
                    for (key, value, default) in [
                        ("period", take("TimeOtp-Period"), step),
                        ("digits", take("TimeOtp-Length"), digits),
                        (
                            "algorithm",
                            match take("TimeOtp-Algorithm").to_ascii_uppercase().as_str() {
                                "HMAC-SHA-1" | "HMAC-SHA1" => "SHA1".to_owned(),
                                "HMAC-SHA-256" | "HMAC-SHA256" => "SHA256".to_owned(),
                                "HMAC-SHA-512" | "HMAC-SHA512" => "SHA512".to_owned(),
                                other => other.to_owned(),
                            },
                            "",
                        ),
                    ] {
                        let value = if value.is_empty() { default } else { &value };
                        if !value.is_empty() {
                            query.append_pair(key, value);
                        }
                    }
                    otp = format!("otpauth://totp/?{}", query.finish());
                }
            }
            out.code(&mut data, &otp, &id);
            let mut skipped_passkey = false;
            for (key, (value, protected)) in fields {
                if value.is_empty() {
                    continue;
                }
                let name = key.to_ascii_lowercase();
                if name.starts_with("kpxc_passkey") || name.starts_with("kpex_passkey") {
                    skipped_passkey = true;
                    continue;
                }
                let reference = has_reference(&value);
                unresolved |= reference;
                let hidden = protected
                    || reference
                    || ["otp", "secret", "password"]
                        .iter()
                        .any(|token| name.contains(token));
                field(
                    &mut data.custom_fields,
                    &id,
                    key,
                    &value,
                    if hidden {
                        CustomFieldKind::Password
                    } else {
                        CustomFieldKind::Text
                    },
                );
            }
            if skipped_passkey {
                out.warn(Warning::PasskeysSkipped, [("title", &data.title)]);
            }
            if data == LoginItemData::default() && entry.attachments.is_empty() {
                out.warn(
                    Warning::InvalidItem,
                    [("itemNumber", &(i + 1).to_string()), ("vaultName", path)],
                );
                continue;
            }
            data.title = out.title(vault, i, &raw_title);
            if unresolved {
                out.warn(Warning::UnresolvedReference, [("title", &data.title)]);
            }
            for link in &entry.attachments {
                let binary = db.binary_pool.get(link.reference).ok_or(Damaged)?;
                let content = binary
                    .reveal_bytes()
                    .map_err(|error| failure(error.into()))?;
                self.expanded += content.len();
                if self.expanded > MAX_INPUT {
                    return Err(Limit);
                }
                out.attach(
                    vault,
                    &link.name,
                    "application/octet-stream",
                    ImportFileSource::Inline {
                        base64: BASE64.encode(content.as_slice()).into(),
                    },
                );
            }
            out.add(vault, ItemDraft::Login(data), false);
        }
        for child in &group.groups {
            if path.len() + child.name.len() > 4096 {
                return Err(Limit);
            }
            let name = if path.is_empty() {
                child.name.clone()
            } else {
                format!("{path}/{}", child.name)
            };
            self.walk(db, child, &name, trash, out)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const XC: &[u8] = include_bytes!("fixtures/xc.kdbx");

    #[test]
    fn opens_keepassxc_with_files_and_omits_the_recycle_bin() {
        let mut out = Preview::default();
        open(XC, "fixture", None, &mut out).unwrap();
        assert!(out
            .warnings
            .iter()
            .any(|w| w.code == Warning::TrashSkipped && &*w.params["count"] == "1"));
        assert!(out
            .warnings
            .iter()
            .any(|w| w.code == Warning::HistorySkipped));
        let file = out.vaults.iter().flat_map(|v| &v.files).next().unwrap();
        assert_eq!(&*file.name, "test.txt");
        assert_eq!(
            match &file.source {
                ImportFileSource::Inline { base64 } => BASE64.decode(base64.as_bytes()).unwrap(),
                _ => panic!(),
            },
            b"Synthetic attachment\n"
        );
        assert!(out.vaults.iter().any(|v| &*v.name == "Work/Servers"));
        assert!(out
            .vaults
            .iter()
            .flat_map(|v| &v.items)
            .any(|i| i.draft.password() == Some("paßwort-123")));
    }

    #[test]
    fn reads_keepass_key_files() {
        let key = BASE64.encode(include_bytes!("fixtures/v2.keyx"));
        let db = include_bytes!("fixtures/v2.kdbx");
        let mut out = Preview::default();
        open(db, "demopass", Some(&key), &mut out).unwrap();
        assert!(!out.vaults.is_empty());
        assert_eq!(open(db, "demopass", None, &mut out), Err(UnlockFailed));
    }

    #[test]
    fn opens_legacy_kdbx() {
        let mut out = Preview::default();
        open(
            include_bytes!("fixtures/v3.kdbx"),
            "demopass",
            None,
            &mut out,
        )
        .unwrap();
        assert!(!out.vaults.is_empty());
    }

    #[test]
    fn refuses_excessive_aes_rounds_before_unlocking() {
        let mut bytes = XC.to_vec();
        // KDBX 3 outer header field 6 is the 64-bit transform round count.
        let start = bytes.windows(3).position(|w| w == [6, 8, 0]).unwrap() + 3;
        bytes[start..start + 8].copy_from_slice(&u64::MAX.to_le_bytes());
        assert_eq!(
            open(&bytes, "fixture", None, &mut Preview::default()),
            Err(Error::UnlockLimit)
        );
    }

    #[test]
    fn refuses_bad_files_and_wrong_passwords() {
        assert_eq!(
            read(&XC[..50], Some("fixture"), None, &mut Preview::default())
                .unwrap_err()
                .0,
            Damaged
        );
        assert_eq!(
            open(XC, "wrong", None, &mut Preview::default()),
            Err(UnlockFailed)
        );
    }

    #[test]
    fn oversized_key_file_is_not_a_bad_password() {
        assert_eq!(
            open(XC, "fixture", Some(""), &mut Preview::default()),
            Err(UnlockFailed)
        );
        let key = BASE64.encode(vec![0; 65 * 1024]);
        assert_eq!(
            open(XC, "fixture", Some(&key), &mut Preview::default()),
            Err(Error::KeyFileLimit)
        );
    }

    #[test]
    fn one_warning_per_passkey_entry_and_no_key_in_the_preview() {
        use neotales_keepass::{Entry, Field};
        for prefix in ["KPEX_PASSKEY", "KPXC_PASSKEY"] {
            let mut db = KeePassDatabase::default();
            let entry = db.add_entry(Entry::new("Site"));
            entry.set_field(Field::new(format!("{prefix}_PRIVATE_KEY_PEM"), "demo"));
            entry.set_field(Field::new(format!("{prefix}_USERNAME"), "example"));
            let mut out = Preview::default();
            Found::default()
                .walk(&db, &db.root, "", false, &mut out)
                .unwrap();
            let ItemDraft::Login(login) = &out.vaults[0].items[0].draft else {
                panic!()
            };
            assert!(login.custom_fields.is_empty());
            assert_eq!(out.warnings.len(), 1);
            assert_eq!(out.warnings[0].code, Warning::PasskeysSkipped);
        }
    }

    #[test]
    fn passwords_can_refer_to_another_entry_but_never_fill_a_visible_field() {
        use neotales_keepass::Field;
        let mut db = KeePassDatabase::default();
        let original = db.add_entry(Entry::new("Site"));
        original.set_field(Field::new("Password", "demo"));
        let id = hex::encode(original.id.as_bytes());
        let target = db.add_entry(Entry::new("Other"));
        let reference = format!("{{REF:P@I:{id}}}");
        target.set_field(Field::new("Password", &reference));
        target.set_field(Field::new("UserName", &reference));
        target.set_field(Field::new(
            "URL",
            format!("{{REF:A@I:{}}}", hex::encode(target.id.as_bytes())),
        ));
        let mut out = Preview::default();
        let mut found = Found::default();
        found.index(&db, &db.root);
        found.walk(&db, &db.root, "", false, &mut out).unwrap();
        let ItemDraft::Login(login) = &out.vaults[0].items[1].draft else {
            panic!()
        };
        assert_eq!(login.password.as_deref(), Some("demo"));
        assert!(login.username.is_none());
        assert_eq!(login.custom_fields.len(), 2);
        assert_eq!(out.warnings.len(), 1);
        assert_eq!(out.warnings[0].code, Warning::UnresolvedReference);
    }

    #[test]
    fn references_in_custom_fields_and_titles_are_not_silently_kept_as_text() {
        use neotales_keepass::Field;
        let mut db = KeePassDatabase::default();
        let entry = db.add_entry(Entry::new("{REF:P@T:Example}"));
        entry.set_field(Field::new("Other", "{REF:U@T:Other}"));
        let mut out = Preview::default();
        Found::default()
            .walk(&db, &db.root, "", false, &mut out)
            .unwrap();
        let ItemDraft::Login(login) = &out.vaults[0].items[0].draft else {
            panic!()
        };
        assert!(!login.title.contains("REF:"));
        assert_eq!(login.custom_fields.len(), 2);
        assert!(login
            .custom_fields
            .iter()
            .all(|f| f.field_type == CustomFieldKind::Password));
        assert!(out
            .warnings
            .iter()
            .any(|w| w.code == Warning::UnresolvedReference));
    }

    #[test]
    fn keepass_algorithm_names_preserve_the_digest() {
        use neotales_keepass::{Entry, Field};
        for (name, expected) in [
            ("HMAC-SHA-256", crate::TotpAlgorithm::Sha256),
            ("HMAC-SHA-512", crate::TotpAlgorithm::Sha512),
        ] {
            let mut db = KeePassDatabase::default();
            let entry = db.add_entry(Entry::new("OTP"));
            entry.set_field(Field::new("TimeOtp-Secret-Base32", "JBSWY3DPEHPK3PXP"));
            entry.set_field(Field::new("TimeOtp-Algorithm", name));
            let mut out = Preview::default();
            Found::default()
                .walk(&db, &db.root, "", false, &mut out)
                .unwrap();
            let ItemDraft::Login(login) = &out.vaults[0].items[0].draft else {
                panic!()
            };
            assert_eq!(login.totp_algorithm, Some(expected));
            assert!(out.warnings.is_empty());
        }
    }
}
